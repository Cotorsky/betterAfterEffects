//! The empty places of the Timeline (docs/reference/ae/interaction/empty-places.md):
//! what of the rows no name, switch, value, bar or keyframe takes, and what is
//! below them.

use super::*;

impl TimelinePanel {
    /// The outline and the time graph, under everything that is drawn on them:
    /// a click deselects all, a drag draws a box, the right button opens AE 26's
    /// comp menu (New ▸, Composition Settings, Preview ▸ …).
    ///
    /// Called before the rows: what they put here lies over it. Both sides take
    /// clicks and drags, so nothing beside the pointer is hit in their stead
    /// (egui reaches 5 points far, into the next row).
    pub(super) fn empty_places(
        &mut self,
        ui: &mut Ui,
        cx: &mut PanelContext<'_>,
        session: &SharedSession,
        info: &CompInfo,
        outline: Rect,
        graph: Rect,
    ) {
        let places = [
            (outline, "outline_bg", "Timeline Layer List"),
            (graph, "graph_bg", "Time Graph"),
        ];
        // The Graph Editor has its own.
        for (rect, id, name) in places.into_iter().take(2 - usize::from(self.graph_mode)) {
            let bg = ui
                .interact(rect, ui.id().with(id), Sense::click_and_drag())
                .labeled(egui::WidgetType::Other, tr(name));
            // From where the button went down, not where the drag was recognised
            // (a few points later), or a tight marquee misses keys there (#551).
            if bg.drag_started_by(egui::PointerButton::Primary)
                && let Some(origin) = ui
                    .input(|i| i.pointer.press_origin())
                    .or_else(|| bg.interact_pointer_pos())
            {
                let mode = MarqueeMode::of(ui.input(|i| i.modifiers));
                let base = MarqueeBase::of(&session.lock());
                self.drag = Some(if id == "graph_bg" {
                    Drag::Marquee { origin, mode, base }
                } else {
                    Drag::LayerMarquee { origin, mode, base }
                });
            }
            if bg.clicked() {
                session.lock().deselect_all();
            }
            let mut chosen = None;
            crate::common::context_menu(&bg, &mut |ui| {
                chosen = crate::context_menu::show(ui, cx, crate::context_menu::TIMELINE_BLANK);
            });
            if chosen == Some("Rename") {
                rename_comp(cx, session, &info.path);
            }
        }
    }
}
