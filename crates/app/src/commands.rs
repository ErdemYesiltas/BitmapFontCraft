use craft::ui::contract::CommandSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, CommandSet)]
#[command(prefix = "bitmapfontcraft")]
#[non_exhaustive]
pub enum AppCommand {
    #[command(label = "Open…", default = "Cmd+O")]
    Open,
    #[command(label = "Save", default = "Cmd+S")]
    Save,
    #[command(label = "Save As…", default = "Cmd+Shift+S")]
    SaveAs,
    #[command(label = "Export ZIP…", default = "Cmd+E")]
    Export,
    #[command(label = "Undo", default = "Cmd+Z")]
    Undo,
    #[command(label = "Redo", default = "Cmd+Shift+Z")]
    Redo,
    #[command(label = "Zoom In", icon = "zoom_in", default = "Cmd+=", default = "Cmd++")]
    ZoomIn,
    #[command(label = "Zoom Out", icon = "zoom_out", default = "Cmd+-")]
    ZoomOut,
    #[command(label = "Fit on Screen", default = "Cmd+0")]
    ZoomFit,
    #[command(label = "Actual Pixels", default = "Cmd+1")]
    ZoomActual,
}
