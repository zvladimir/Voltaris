//! Formulas: a small infix expression language compatible with SPICE expressions.
//!
//! Syntax: numbers, `+ - * / **`, comparisons (`< <= > >= == !=`, giving 1 or 0), `a ? b : c`,
//! functions `min max abs sqrt exp ln pow`, names (`vbat`, `vout`), and references to a
//! parameter of another block (`Buck.vout`, or `"Buck 1".vout` for names with spaces).
//! There are no loops, assignments or I/O; evaluation always terminates.
//!
//! Units are not checked yet (all values are plain SI numbers).

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    Var(String),
    /// Parameter of another block.
    Ref {
        block: String,
        param: String,
    },
    Neg(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Character offset in the source.
    pub pos: usize,
    pub message: &'static str,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at position {}", self.message, self.pos + 1)
    }
}

impl std::error::Error for ParseError {}

#[derive(Debug, Clone, PartialEq)]
pub enum EvalError {
    UnknownVariable(String),
    UnknownReference {
        block: String,
        param: String,
    },
    /// Division by zero, `sqrt` of a negative number, a non-finite result, …
    Domain(&'static str),
    /// Already reported elsewhere (a dependency failed).
    Failed,
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownVariable(n) => write!(f, "unknown name {n}"),
            Self::UnknownReference { block, param } => {
                write!(f, "unknown reference {block}.{param}")
            }
            Self::Domain(what) => f.write_str(what),
            Self::Failed => f.write_str("depends on a failed formula"),
        }
    }
}

impl std::error::Error for EvalError {}

/// Where names and references get their values.
pub trait Env {
    fn var(&self, name: &str) -> Result<f64, EvalError>;
    fn reference(&self, block: &str, param: &str) -> Result<f64, EvalError>;
}

/// (name, number of arguments; `None` = at least two).
const FUNCTIONS: &[(&str, Option<usize>)] = &[
    ("min", None),
    ("max", None),
    ("abs", Some(1)),
    ("sqrt", Some(1)),
    ("exp", Some(1)),
    ("ln", Some(1)),
    ("pow", Some(2)),
];

pub fn is_function(name: &str) -> bool {
    FUNCTIONS.iter().any(|(n, _)| *n == name)
}

// ---------------------------------------------------------------- lexer

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Str(String),
    Punct(&'static str),
}

const PUNCT: &[&str] = &[
    "**", "<=", ">=", "==", "!=", "+", "-", "*", "/", "<", ">", "?", ":", "(", ")", ",", ".",
];

fn lex(src: &str) -> Result<Vec<(Tok, usize)>, ParseError> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let start = i;
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit()
            || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
        {
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let mut j = i + 1;
                if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                    j += 1;
                }
                if j < chars.len() && chars[j].is_ascii_digit() {
                    while j < chars.len() && chars[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            let text: String = chars[start..i].iter().collect();
            let n = text.parse::<f64>().map_err(|_| ParseError {
                pos: start,
                message: "invalid number",
            })?;
            out.push((Tok::Num(n), start));
        } else if c.is_alphabetic() || c == '_' {
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            out.push((Tok::Ident(chars[start..i].iter().collect()), start));
        } else if c == '"' {
            i += 1;
            let begin = i;
            while i < chars.len() && chars[i] != '"' {
                i += 1;
            }
            if i >= chars.len() {
                return Err(ParseError {
                    pos: start,
                    message: "unterminated quoted name",
                });
            }
            out.push((Tok::Str(chars[begin..i].iter().collect()), start));
            i += 1;
        } else {
            let rest: String = chars[i..].iter().take(2).collect();
            let Some(p) = PUNCT.iter().find(|p| rest.starts_with(**p)) else {
                return Err(ParseError {
                    pos: start,
                    message: "unexpected character",
                });
            };
            i += p.chars().count();
            out.push((Tok::Punct(p), start));
        }
    }
    Ok(out)
}

// --------------------------------------------------------------- parser

/// Deepest nesting of brackets, signs and conditions. The parser, the evaluator and the drop of
/// the tree all recurse, and a formula must never be able to overflow the stack of a thread.
const MAX_DEPTH: usize = 300;

/// Longest formula, in characters.
pub const MAX_FORMULA_CHARS: usize = 8192;

struct Parser<'a> {
    toks: Vec<(Tok, usize)>,
    at: usize,
    end: usize,
    depth: usize,
    /// Functions beyond the built-in ones, with their number of arguments (data tables).
    extra: &'a [(&'a str, usize)],
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at).map(|(t, _)| t)
    }

    fn pos(&self) -> usize {
        self.toks.get(self.at).map_or(self.end, |(_, p)| *p)
    }

    fn eat(&mut self, p: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Punct(q)) if *q == p) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, p: &str, message: &'static str) -> Result<(), ParseError> {
        if self.eat(p) {
            Ok(())
        } else {
            Err(ParseError {
                pos: self.pos(),
                message,
            })
        }
    }

    /// Runs `f` one level deeper; too deep is an error, not a stack overflow.
    fn nested<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, ParseError>,
    ) -> Result<T, ParseError> {
        if self.depth >= MAX_DEPTH {
            return Err(ParseError {
                pos: self.pos(),
                message: "the formula is nested too deeply",
            });
        }
        self.depth += 1;
        let out = f(self);
        self.depth -= 1;
        out
    }

    fn cond(&mut self) -> Result<Expr, ParseError> {
        self.nested(Self::cond_inner)
    }

    fn cond_inner(&mut self) -> Result<Expr, ParseError> {
        let c = self.cmp()?;
        if self.eat("?") {
            let a = self.cond()?;
            self.expect(":", "expected ':' in a ? b : c")?;
            let b = self.cond()?;
            return Ok(Expr::Cond(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(c)
    }

    fn cmp(&mut self) -> Result<Expr, ParseError> {
        let l = self.add()?;
        for (p, op) in [
            ("<=", BinOp::Le),
            (">=", BinOp::Ge),
            ("==", BinOp::Eq),
            ("!=", BinOp::Ne),
            ("<", BinOp::Lt),
            (">", BinOp::Gt),
        ] {
            if self.eat(p) {
                let r = self.add()?;
                return Ok(Expr::Bin(op, Box::new(l), Box::new(r)));
            }
        }
        Ok(l)
    }

    fn add(&mut self) -> Result<Expr, ParseError> {
        let mut l = self.mul()?;
        loop {
            let op = if self.eat("+") {
                BinOp::Add
            } else if self.eat("-") {
                BinOp::Sub
            } else {
                return Ok(l);
            };
            let r = self.mul()?;
            l = Expr::Bin(op, Box::new(l), Box::new(r));
        }
    }

    fn mul(&mut self) -> Result<Expr, ParseError> {
        let mut l = self.unary()?;
        loop {
            let op = if self.eat("*") {
                BinOp::Mul
            } else if self.eat("/") {
                BinOp::Div
            } else {
                return Ok(l);
            };
            let r = self.unary()?;
            l = Expr::Bin(op, Box::new(l), Box::new(r));
        }
    }

    fn unary(&mut self) -> Result<Expr, ParseError> {
        self.nested(Self::unary_inner)
    }

    fn unary_inner(&mut self) -> Result<Expr, ParseError> {
        if self.eat("-") {
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        if self.eat("+") {
            return self.unary();
        }
        self.pow()
    }

    /// `**` binds tighter than unary minus on its left (`-2 ** 2` is `-4`) and is right-associative.
    fn pow(&mut self) -> Result<Expr, ParseError> {
        let base = self.primary()?;
        if self.eat("**") {
            let exp = self.unary()?;
            return Ok(Expr::Bin(BinOp::Pow, Box::new(base), Box::new(exp)));
        }
        Ok(base)
    }

    fn member(&mut self, block: String) -> Result<Expr, ParseError> {
        match self.peek().cloned() {
            Some(Tok::Ident(param)) => {
                self.at += 1;
                Ok(Expr::Ref { block, param })
            }
            _ => Err(ParseError {
                pos: self.pos(),
                message: "expected a parameter name after '.'",
            }),
        }
    }

    fn primary(&mut self) -> Result<Expr, ParseError> {
        let pos = self.pos();
        match self.peek().cloned() {
            Some(Tok::Num(n)) => {
                self.at += 1;
                Ok(Expr::Num(n))
            }
            Some(Tok::Str(block)) => {
                self.at += 1;
                self.expect(".", "expected '.' after a quoted block name")?;
                self.member(block)
            }
            Some(Tok::Ident(name)) => {
                self.at += 1;
                if self.eat("(") {
                    let mut args = Vec::new();
                    if !self.eat(")") {
                        loop {
                            args.push(self.cond()?);
                            if self.eat(")") {
                                break;
                            }
                            self.expect(",", "expected ',' or ')'")?;
                        }
                    }
                    let arity = match FUNCTIONS.iter().find(|(n, _)| *n == name) {
                        Some((_, arity)) => *arity,
                        None => match self.extra.iter().find(|(n, _)| *n == name) {
                            Some((_, n)) => Some(*n),
                            None => {
                                return Err(ParseError {
                                    pos,
                                    message: "unknown function",
                                })
                            }
                        },
                    };
                    let ok = arity.map_or(args.len() >= 2, |n| args.len() == n);
                    if !ok {
                        return Err(ParseError {
                            pos,
                            message: "wrong number of arguments",
                        });
                    }
                    Ok(Expr::Call(name, args))
                } else if self.eat(".") {
                    self.member(name)
                } else {
                    Ok(Expr::Var(name))
                }
            }
            Some(Tok::Punct("(")) => {
                self.at += 1;
                let e = self.cond()?;
                self.expect(")", "expected ')'")?;
                Ok(e)
            }
            _ => Err(ParseError {
                pos,
                message: "expected a value",
            }),
        }
    }
}

pub fn parse(src: &str) -> Result<Expr, ParseError> {
    parse_with(src, &[])
}

/// Like [`parse`], and `extra` lists more functions (name, number of arguments): the data tables
/// of a custom block.
pub fn parse_with(src: &str, extra: &[(&str, usize)]) -> Result<Expr, ParseError> {
    if src.chars().count() > MAX_FORMULA_CHARS {
        return Err(ParseError {
            pos: MAX_FORMULA_CHARS,
            message: "the formula is too long",
        });
    }
    let toks = lex(src)?;
    let mut p = Parser {
        toks,
        at: 0,
        end: src.chars().count(),
        depth: 0,
        extra,
    };
    let e = p.cond()?;
    if p.at < p.toks.len() {
        return Err(ParseError {
            pos: p.pos(),
            message: "unexpected input",
        });
    }
    Ok(e)
}

// ------------------------------------------------------------ evaluation

fn finite(x: f64) -> Result<f64, EvalError> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err(EvalError::Domain("result is not a finite number"))
    }
}

pub fn eval(e: &Expr, env: &dyn Env) -> Result<f64, EvalError> {
    let v = match e {
        Expr::Num(n) => *n,
        Expr::Var(n) => env.var(n)?,
        Expr::Ref { block, param } => env.reference(block, param)?,
        Expr::Neg(a) => -eval(a, env)?,
        Expr::Bin(op, a, b) => {
            let (x, y) = (eval(a, env)?, eval(b, env)?);
            let flag = |b: bool| if b { 1.0 } else { 0.0 };
            match op {
                BinOp::Add => x + y,
                BinOp::Sub => x - y,
                BinOp::Mul => x * y,
                BinOp::Div if y == 0.0 => return Err(EvalError::Domain("division by zero")),
                BinOp::Div => x / y,
                BinOp::Pow => x.powf(y),
                BinOp::Lt => flag(x < y),
                BinOp::Le => flag(x <= y),
                BinOp::Gt => flag(x > y),
                BinOp::Ge => flag(x >= y),
                BinOp::Eq => flag(x == y),
                BinOp::Ne => flag(x != y),
            }
        }
        Expr::Cond(c, a, b) => {
            if eval(c, env)? != 0.0 {
                eval(a, env)?
            } else {
                eval(b, env)?
            }
        }
        Expr::Call(name, args) => {
            let vals = args
                .iter()
                .map(|a| eval(a, env))
                .collect::<Result<Vec<_>, _>>()?;
            match name.as_str() {
                "min" => vals.iter().copied().fold(f64::INFINITY, f64::min),
                "max" => vals.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                "abs" => vals[0].abs(),
                "sqrt" if vals[0] < 0.0 => {
                    return Err(EvalError::Domain("square root of a negative number"))
                }
                "sqrt" => vals[0].sqrt(),
                "exp" => vals[0].exp(),
                "ln" if vals[0] <= 0.0 => {
                    return Err(EvalError::Domain("logarithm of a non-positive number"))
                }
                "ln" => vals[0].ln(),
                "pow" => vals[0].powf(vals[1]),
                _ => return Err(EvalError::Domain("unknown function")),
            }
        }
    };
    finite(v)
}

/// Names (`Var`) and references (`Ref`) an expression uses, in order of appearance.
pub fn names(e: &Expr, vars: &mut Vec<String>, refs: &mut Vec<(String, String)>) {
    match e {
        Expr::Num(_) => {}
        Expr::Var(n) => {
            if !vars.contains(n) {
                vars.push(n.clone());
            }
        }
        Expr::Ref { block, param } => {
            let r = (block.clone(), param.clone());
            if !refs.contains(&r) {
                refs.push(r);
            }
        }
        Expr::Neg(a) => names(a, vars, refs),
        Expr::Bin(_, a, b) => {
            names(a, vars, refs);
            names(b, vars, refs);
        }
        Expr::Cond(c, a, b) => {
            names(c, vars, refs);
            names(a, vars, refs);
            names(b, vars, refs);
        }
        Expr::Call(_, args) => args.iter().for_each(|a| names(a, vars, refs)),
    }
}

/// The same formula with the references to the block `old` pointing at `new`; `None` when no
/// reference names `old`.
pub fn rename_refs(e: &Expr, old: &str, new: &str) -> Option<Expr> {
    fn go(e: &Expr, old: &str, new: &str, changed: &mut bool) -> Expr {
        match e {
            Expr::Num(_) | Expr::Var(_) => e.clone(),
            Expr::Ref { block, param } if block == old => {
                *changed = true;
                Expr::Ref {
                    block: new.to_owned(),
                    param: param.clone(),
                }
            }
            Expr::Ref { .. } => e.clone(),
            Expr::Neg(a) => Expr::Neg(Box::new(go(a, old, new, changed))),
            Expr::Bin(op, a, b) => Expr::Bin(
                *op,
                Box::new(go(a, old, new, changed)),
                Box::new(go(b, old, new, changed)),
            ),
            Expr::Cond(c, a, b) => Expr::Cond(
                Box::new(go(c, old, new, changed)),
                Box::new(go(a, old, new, changed)),
                Box::new(go(b, old, new, changed)),
            ),
            Expr::Call(n, args) => Expr::Call(
                n.clone(),
                args.iter().map(|a| go(a, old, new, changed)).collect(),
            ),
        }
    }
    let mut changed = false;
    let out = go(e, old, new, &mut changed);
    changed.then_some(out)
}

/// Replaces every `Var` named `old` by `new`; `None` when nothing changed.
pub fn rename_vars(e: &Expr, old: &str, new: &str) -> Option<Expr> {
    fn go(e: &Expr, old: &str, new: &str, changed: &mut bool) -> Expr {
        match e {
            Expr::Num(_) | Expr::Ref { .. } => e.clone(),
            Expr::Var(n) if n == old => {
                *changed = true;
                Expr::Var(new.to_owned())
            }
            Expr::Var(_) => e.clone(),
            Expr::Neg(a) => Expr::Neg(Box::new(go(a, old, new, changed))),
            Expr::Bin(op, a, b) => Expr::Bin(
                *op,
                Box::new(go(a, old, new, changed)),
                Box::new(go(b, old, new, changed)),
            ),
            Expr::Cond(c, a, b) => Expr::Cond(
                Box::new(go(c, old, new, changed)),
                Box::new(go(a, old, new, changed)),
                Box::new(go(b, old, new, changed)),
            ),
            Expr::Call(n, args) => Expr::Call(
                n.clone(),
                args.iter().map(|a| go(a, old, new, changed)).collect(),
            ),
        }
    }
    let mut changed = false;
    let out = go(e, old, new, &mut changed);
    changed.then_some(out)
}

/// Replaces every `Var` / `Ref` for which `f` gives a value by that number.
pub fn substitute(
    e: &Expr,
    f: &mut dyn FnMut(&Expr) -> Result<Option<f64>, EvalError>,
) -> Result<Expr, EvalError> {
    Ok(match e {
        Expr::Num(_) => e.clone(),
        Expr::Var(_) | Expr::Ref { .. } => match f(e)? {
            Some(v) => Expr::Num(v),
            None => e.clone(),
        },
        Expr::Neg(a) => Expr::Neg(Box::new(substitute(a, f)?)),
        Expr::Bin(op, a, b) => Expr::Bin(
            *op,
            Box::new(substitute(a, f)?),
            Box::new(substitute(b, f)?),
        ),
        Expr::Cond(c, a, b) => Expr::Cond(
            Box::new(substitute(c, f)?),
            Box::new(substitute(a, f)?),
            Box::new(substitute(b, f)?),
        ),
        Expr::Call(n, args) => Expr::Call(
            n.clone(),
            args.iter()
                .map(|a| substitute(a, f))
                .collect::<Result<_, _>>()?,
        ),
    })
}

// -------------------------------------------------------------- printing

impl BinOp {
    fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Pow => "**",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::Eq => "==",
            Self::Ne => "!=",
        }
    }
}

/// Fully parenthesised, so the text means the same in any parser (including SPICE's).
impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Num(n) => write!(f, "{n}"),
            Self::Var(n) => f.write_str(n),
            Self::Ref { block, param } => {
                if block.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    write!(f, "{block}.{param}")
                } else {
                    write!(f, "\"{block}\".{param}")
                }
            }
            Self::Neg(a) => write!(f, "(-{a})"),
            Self::Bin(op, a, b) => write!(f, "({a} {} {b})", op.symbol()),
            Self::Cond(c, a, b) => write!(f, "({c} ? {a} : {b})"),
            Self::Call(n, args) => {
                write!(f, "{n}(")?;
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{a}")?;
                }
                f.write_str(")")
            }
        }
    }
}

/// SPICE text of `e`. `name` maps each remaining variable to a SPICE term (for example
/// `Vin` to `v(n3)`); references must have been substituted before.
pub fn to_spice(e: &Expr, name: &dyn Fn(&str) -> Option<String>) -> Result<String, EvalError> {
    Ok(match e {
        Expr::Num(n) => format!("{n}"),
        Expr::Var(n) => name(n).ok_or_else(|| EvalError::UnknownVariable(n.clone()))?,
        Expr::Ref { block, param } => {
            return Err(EvalError::UnknownReference {
                block: block.clone(),
                param: param.clone(),
            })
        }
        Expr::Neg(a) => format!("(-{})", to_spice(a, name)?),
        Expr::Bin(op, a, b) => format!(
            "({} {} {})",
            to_spice(a, name)?,
            op.symbol(),
            to_spice(b, name)?
        ),
        Expr::Cond(c, a, b) => format!(
            "({} ? {} : {})",
            to_spice(c, name)?,
            to_spice(a, name)?,
            to_spice(b, name)?
        ),
        Expr::Call(n, args) => {
            let parts = args
                .iter()
                .map(|a| to_spice(a, name))
                .collect::<Result<Vec<_>, _>>()?;
            format!("{n}({})", parts.join(", "))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Vars(HashMap<&'static str, f64>);

    impl Env for Vars {
        fn var(&self, name: &str) -> Result<f64, EvalError> {
            self.0
                .get(name)
                .copied()
                .ok_or_else(|| EvalError::UnknownVariable(name.into()))
        }

        fn reference(&self, block: &str, param: &str) -> Result<f64, EvalError> {
            match (block, param) {
                ("Buck", "vout") => Ok(5.0),
                ("Buck 1", "vout") => Ok(3.3),
                _ => Err(EvalError::UnknownReference {
                    block: block.into(),
                    param: param.into(),
                }),
            }
        }
    }

    fn calc(src: &str) -> Result<f64, EvalError> {
        eval(
            &parse(src).unwrap(),
            &Vars(HashMap::from([("vbat", 12.0), ("x", 2.0)])),
        )
    }

    #[test]
    fn arithmetic_and_precedence() {
        assert_eq!(calc("1 + 2 * 3").unwrap(), 7.0);
        assert_eq!(calc("(1 + 2) * 3").unwrap(), 9.0);
        assert_eq!(calc("10 - 4 - 3").unwrap(), 3.0);
        assert_eq!(calc("8 / 4 / 2").unwrap(), 1.0);
        assert_eq!(calc("2 ** 3 ** 2").unwrap(), 512.0);
        assert_eq!(calc("-2 ** 2").unwrap(), -4.0);
        assert_eq!(calc("2 ** -1").unwrap(), 0.5);
        assert_eq!(calc("1e3 + 2.5e-1").unwrap(), 1000.25);
        assert_eq!(calc(".5 * 4").unwrap(), 2.0);
    }

    #[test]
    fn names_references_and_functions() {
        assert_eq!(calc("vbat / 4").unwrap(), 3.0);
        assert_eq!(calc("Buck.vout * 2").unwrap(), 10.0);
        assert_eq!(calc("\"Buck 1\".vout + 0.7").unwrap(), 4.0);
        assert_eq!(calc("min(vbat, 5, 7)").unwrap(), 5.0);
        assert_eq!(calc("max(1, x)").unwrap(), 2.0);
        assert_eq!(calc("abs(-3) + sqrt(16) + pow(2, 3)").unwrap(), 15.0);
        assert!((calc("ln(exp(2))").unwrap() - 2.0).abs() < 1e-12);
    }

    #[test]
    fn comparisons_and_conditions() {
        assert_eq!(calc("vbat > 10 ? 1 : 2").unwrap(), 1.0);
        assert_eq!(calc("vbat <= 10 ? 1 : 2").unwrap(), 2.0);
        assert_eq!(calc("(x == 2) + (x != 2)").unwrap(), 1.0);
        assert_eq!(calc("x < 1 ? 10 : x < 3 ? 20 : 30").unwrap(), 20.0);
        // The branch that is not taken is not evaluated.
        assert_eq!(calc("x > 1 ? 4 : 1 / 0").unwrap(), 4.0);
    }

    #[test]
    fn evaluation_errors() {
        assert_eq!(calc("1 / 0"), Err(EvalError::Domain("division by zero")));
        assert!(matches!(calc("sqrt(-1)"), Err(EvalError::Domain(_))));
        assert!(matches!(calc("ln(0)"), Err(EvalError::Domain(_))));
        assert!(matches!(calc("pow(10, 1000)"), Err(EvalError::Domain(_))));
        assert_eq!(
            calc("nope + 1"),
            Err(EvalError::UnknownVariable("nope".into()))
        );
        assert!(matches!(
            calc("Nobody.x"),
            Err(EvalError::UnknownReference { .. })
        ));
    }

    #[test]
    fn parse_errors_point_at_the_problem() {
        for (src, pos) in [
            ("1 +", 3),
            ("(1 + 2", 6),
            ("1 2", 2),
            ("foo(1)", 0),
            ("min(1)", 0),
            ("abs(1, 2)", 0),
            ("1 ? 2", 5),
            ("a.", 2),
            ("1 $ 2", 2),
            ("\"abc", 0),
            ("", 0),
        ] {
            let e = parse(src).unwrap_err();
            assert_eq!(e.pos, pos, "{src:?}: {e}");
        }
    }

    #[test]
    fn deep_or_long_formulas_are_errors_not_crashes() {
        let nested = |n: usize| format!("{}1{}", "(".repeat(n), ")".repeat(n));
        assert!(parse(&nested(100)).is_ok());
        assert_eq!(
            parse(&nested(3000)).unwrap_err().message,
            "the formula is nested too deeply"
        );
        assert_eq!(
            parse(&format!("{}1", "-".repeat(5000)))
                .unwrap_err()
                .message,
            "the formula is nested too deeply"
        );
        assert_eq!(
            parse(&format!("{}1", "1+".repeat(MAX_FORMULA_CHARS)))
                .unwrap_err()
                .message,
            "the formula is too long"
        );
        // A long sum is flat and stays welcome.
        assert!(parse(&format!("{}1", "1+".repeat(2000))).is_ok());
    }

    #[test]
    fn collects_names() {
        let e = parse("vbat * Buck.vout + min(x, vbat)").unwrap();
        let (mut vars, mut refs) = (Vec::new(), Vec::new());
        names(&e, &mut vars, &mut refs);
        assert_eq!(vars, ["vbat", "x"]);
        assert_eq!(refs, [("Buck".to_owned(), "vout".to_owned())]);
    }

    #[test]
    fn substitution_keeps_unresolved_names() {
        let e = parse("vout / Vin + k").unwrap();
        let s = substitute(&e, &mut |n| {
            Ok(match n {
                Expr::Var(v) if v == "vout" => Some(5.0),
                Expr::Var(v) if v == "k" => Some(0.1),
                _ => None,
            })
        })
        .unwrap();
        assert_eq!(s.to_string(), "((5 / Vin) + 0.1)");
    }

    #[test]
    fn printing_roundtrips_and_translates_to_spice() {
        for src in [
            "-2 ** 2 + 1",
            "a > 1 ? b : c * 2",
            "min(a, 3) / (b - c)",
            "\"Buck 1\".vout * 2",
        ] {
            let e = parse(src).unwrap();
            assert_eq!(parse(&e.to_string()).unwrap(), e, "{src}");
        }
        let e = parse("min(1, Vin / 2) * (Iout > 0.5 ? 0.9 : 0.8)").unwrap();
        let text = to_spice(&e, &|n| match n {
            "Vin" => Some("v(n1)".into()),
            "Iout" => Some("v(b0_io)".into()),
            _ => None,
        })
        .unwrap();
        assert_eq!(
            text,
            "(min(1, (v(n1) / 2)) * ((v(b0_io) > 0.5) ? 0.9 : 0.8))"
        );
        assert!(to_spice(&parse("zzz").unwrap(), &|_| None).is_err());
    }
}
