//! The Timeline while no comp is open, as AE 26.2.1 draws it: the titles of the columns, the
//! time navigator, a ruler without numbers and the line between the layers and the time graph.

use super::*;

/// The ruler's row under its ticks, where the work area bar would be.
const RULER: Color32 = Color32::from_rgb(0x21, 0x21, 0x21);

/// The ruler is in so many equal parts.
const PARTS: u16 = 15;

/// The line between the layers and the time graph, from the titles to the footer.
pub(super) fn divider(p: &egui::Painter, graph_left: f32, body: Rect) {
    let line = Stroke::new(1.0, color::APP_BG);
    p.vline(graph_left + 0.5, body.y_range(), line);
}

impl TimelinePanel {
    /// The panel `full` without a comp, its time graph between `left` and `right`. The search
    /// field, the columns and the buttons for them at the bottom do what they do with one.
    pub(super) fn without_comp(
        &mut self,
        ui: &mut Ui,
        full: Rect,
        cols: &Cols,
        left: f32,
        right: f32,
    ) {
        let [head, colrow, body, foot] = bands(full);
        self.search_ui(ui, head, cols);
        let p = ui.painter().clone();
        for (nth, icon) in [
            Icon::GraphEditor,
            Icon::MotionBlur,
            Icon::FrameBlend,
            Icon::Shy,
            Icon::MiniFlowchart,
            Icon::FastPreview,
        ]
        .into_iter()
        .enumerate()
        {
            let button = header::comp_switch(head, cols, nth);
            icons::paint(&p, button.shrink(2.0), icon, color::ICON_DIM);
        }
        p.hline(
            head.x_range(),
            head.bottom() - 0.5,
            Stroke::new(1.0, color::SEPARATOR),
        );
        self.column_titles(ui, colrow, cols, left);

        let ruler = Rect::from_min_max(pos2(left, head.top()), pos2(right, colrow.bottom()));
        p.rect_filled(ruler, 0.0, color::PANEL);
        let whole = header::navigator_span(ruler);
        header::paint_navigator(&p, whole);
        let row = head.top() + 30.0..=head.top() + 46.0;
        let row = Rect::from_x_y_ranges(ruler.x_range(), row);
        p.rect_filled(row, 0.0, RULER);
        for i in 0..=PARTS {
            let x = whole.left() + whole.width() * f32::from(i) / f32::from(PARTS);
            let tick = Stroke::new(1.0, color::TEXT);
            p.vline(x, row.top()..=row.top() + 6.0, tick);
        }
        for (y, line) in [
            (row.bottom() + 0.5, color::APP_BG),
            (colrow.bottom() - 0.5, color::SEPARATOR),
        ] {
            p.hline(ruler.x_range(), y, Stroke::new(1.0, line));
        }

        let graph = Rect::from_x_y_ranges(left..=right, body.y_range());
        p.rect_filled(graph, 0.0, color::TIMELINE_BG);
        divider(&p, left, body);
        self.footer(ui, foot, None, left, self.switches_x(full, cols), None);
        self.columns.scrollbar(ui, foot, cols);
    }
}
