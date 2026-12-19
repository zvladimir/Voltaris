//! Charts, tables and text fields placed on the schematic.

use serde::{Deserialize, Serialize};

use crate::Uuid;

/// What a curve measures; the unit follows from it. Used by results and by chart widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Quantity {
    VIn,
    VOut,
    IIn,
    IOut,
    PIn,
    POut,
    PLoss,
    /// Whole system: power drawn from the sources.
    PSources,
    /// Whole system: power consumed by the loads.
    PLoads,
}

impl Quantity {
    pub fn unit(self) -> &'static str {
        match self {
            Self::VIn | Self::VOut => "V",
            Self::IIn | Self::IOut => "A",
            _ => "W",
        }
    }
}

/// Where a chart widget takes its curves from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum ChartSource {
    /// The timeline run that is selected in the Timeline panel.
    Timeline,
    /// The last transient simulation.
    Transient,
}

/// The unit of a chart's axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum ChartUnit {
    V,
    A,
    W,
}

impl ChartUnit {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::V => "V",
            Self::A => "A",
            Self::W => "W",
        }
    }
}

/// One curve of a chart: a quantity of a block (`None`: of the whole system).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ChartSeriesRef {
    pub block: Option<Uuid>,
    pub quantity: Quantity,
}

/// A chart placed on the schematic. Its position is in `Project::layout` like a block's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ChartWidget {
    pub id: Uuid,
    pub title: String,
    pub source: ChartSource,
    /// Unit of the axis; every curve must be a quantity of this unit.
    pub unit: ChartUnit,
    pub series: Vec<ChartSeriesRef>,
    /// Size on the canvas.
    pub width: f64,
    pub height: f64,
}

/// A column of a table widget: a result quantity of a block (or of the system).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum TableColumn {
    VIn,
    VOut,
    IIn,
    IOut,
    PIn,
    POut,
    PLoss,
    /// Efficiency, `p_out / p_in`.
    Eta,
}

/// A table of calculation results placed on the schematic: one row per listed block (and one for
/// the whole system), one column per quantity. It shows the last quick calculation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct TableWidget {
    pub id: Uuid,
    pub title: String,
    /// Blocks shown as rows, in this order.
    pub blocks: Vec<Uuid>,
    /// A last row with the totals of the system.
    pub system: bool,
    pub columns: Vec<TableColumn>,
    pub width: f64,
    pub height: f64,
}

/// A text field placed on the schematic. The text is Markdown-like (headings, bold, italic,
/// lists, code) and may contain `{variable}` references that the frontend fills in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct TextWidget {
    pub id: Uuid,
    pub text: String,
    /// Base font size in pixels.
    pub font_size: f64,
    pub width: f64,
    pub height: f64,
}

/// A page frame on the schematic: a sheet of a report. What lies inside it (blocks, charts,
/// tables, texts) travels with it when it is moved, and an export can take just this area.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PageWidget {
    pub id: Uuid,
    pub title: String,
    pub width: f64,
    pub height: f64,
}

/// Smallest and largest size of a page (canvas units).
pub const PAGE_SIZE: (f64, f64) = (80.0, 20_000.0);

/// Longest page title, in bytes.
pub const PAGE_TITLE_MAX_BYTES: usize = 200;

/// Longest text of a text field, in bytes.
pub const TEXT_MAX_BYTES: usize = 20_000;

/// Smallest and largest size of a text field (canvas units).
pub const TEXT_SIZE: (f64, f64) = (40.0, 4000.0);

/// Range of the base font size.
pub const FONT_SIZE: (f64, f64) = (8.0, 72.0);

/// Most rows and columns in one table.
pub const TABLE_MAX_BLOCKS: usize = 200;

pub const TABLE_MAX_COLUMNS: usize = 8;

/// Smallest and largest chart size (canvas units).
pub const CHART_SIZE: (f64, f64) = (160.0, 4000.0);

/// Most curves in one chart.
pub const CHART_MAX_SERIES: usize = 16;
