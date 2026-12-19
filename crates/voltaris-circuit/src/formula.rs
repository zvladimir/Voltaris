//! Reads a formula of the model as a circuit expression.

use voltaris_model::EvalError;
use voltaris_solver::{BinOp, Expr};

/// Reads a formula of the model: its variables become the expressions `name` gives them.
/// References to other blocks must have been substituted before.
pub fn expr_from_formula(
    e: &voltaris_model::Expr,
    name: &dyn Fn(&str) -> Option<Expr>,
) -> Result<Expr, EvalError> {
    use voltaris_model::{BinOp as M, Expr as F};
    let sub = |x: &F| expr_from_formula(x, name).map(Box::new);
    Ok(match e {
        F::Num(n) => Expr::Num(*n),
        F::Var(n) => name(n).ok_or_else(|| EvalError::UnknownVariable(n.clone()))?,
        F::Ref { block, param } => {
            return Err(EvalError::UnknownReference {
                block: block.clone(),
                param: param.clone(),
            })
        }
        F::Neg(a) => Expr::Neg(sub(a)?),
        F::Bin(op, a, b) => {
            let op = match op {
                M::Add => BinOp::Add,
                M::Sub => BinOp::Sub,
                M::Mul => BinOp::Mul,
                M::Div => BinOp::Div,
                M::Pow => BinOp::Pow,
                M::Lt => BinOp::Lt,
                M::Le => BinOp::Le,
                M::Gt => BinOp::Gt,
                M::Ge => BinOp::Ge,
                M::Eq => BinOp::Eq,
                M::Ne => BinOp::Ne,
            };
            Expr::Bin(op, sub(a)?, sub(b)?)
        }
        F::Cond(c, a, b) => Expr::Cond(sub(c)?, sub(a)?, sub(b)?),
        F::Call(n, args) => Expr::Call(
            n.clone(),
            args.iter()
                .map(|a| expr_from_formula(a, name))
                .collect::<Result<_, _>>()?,
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use voltaris_solver::v;

    #[test]
    fn reads_a_formula() {
        let f = voltaris_model::parse_formula("Vin > 10 ? 0.9 : 3.3 / Vout").unwrap();
        let e = expr_from_formula(&f, &|n| match n {
            "Vin" => Some(v("n1")),
            "Vout" => Some(v("n2")),
            _ => None,
        })
        .unwrap();
        assert_eq!(e.to_string(), "(v(n1) > 10 ? 0.9 : 3.3/v(n2))");
        assert!(expr_from_formula(&f, &|_| None).is_err());
    }
}
