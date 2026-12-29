//! Dispatch only the result back onto the event loop, even for a modal plug-in.

use super::*;
use bae_aex::effect::dialog::{self, DialogAction};
use bae_aex::effect::drawn;
use bae_model::{BY_ITSELF, PREVIEW, PrimPath, UNDO_GROUP, UndoGroup};

/// A question to an AE plug-in no window belongs to: what a change of the user's
/// means for its other parameters and which controls it shows.
struct Question {
    /// Its `step` is the undo step the answer belongs to (`None`: no step of the
    /// user's).
    request: dialog::Request,
    stage: bae_model::Stage,
    renderer: Box<dyn FnOnce() -> bae_render::Renderer + Send>,
    base: Option<std::path::PathBuf>,
    /// The window a plug-in's own one belongs to (Windows).
    owner: usize,
}

pub(super) struct Questions {
    send: std::sync::mpsc::Sender<Question>,
    last: std::time::Instant,
}

/// Whether the user changes values with command `id`: not Reset, a preset or a
/// script, after which AE only asks which controls to show.
fn is_users_edit(id: &str) -> bool {
    matches!(id, "attr.set" | "attr.set_at" | "attr.set_many")
}

impl Shell {
    /// Runs a command on the project; AE plug-ins hear of the changes to their
    /// parameters, and their answer joins the command's undo step. So do the
    /// sliders of a color picked for one of BAE's own effects.
    pub(super) fn run_watched(&mut self, inv: &mut Invocation) -> Outcome {
        let preview = inv.params.get(PREVIEW).is_some_and(|p| p == true);
        let edit = is_users_edit(&inv.id);
        if preview || matches!(inv.id.as_str(), ids::UNDO | ids::REDO) || !(edit || dialog::any()) {
            return self.document.run(inv);
        }
        let step = (edit || inv.id.starts_with("effect."))
            .then(|| inv.params.as_object_mut())
            .flatten()
            .and_then(|params| {
                let step = params
                    .entry(UNDO_GROUP)
                    .or_insert_with(|| serde_json::json!(UndoGroup::new()));
                serde_json::from_value(step.clone()).ok()
            });
        let before = dialog::before(self.document.stage());
        let outcome = self.document.run(inv);
        if matches!(outcome, Outcome::Changed) {
            for (effect, action) in dialog::questions(self.document.stage(), before, edit) {
                self.ask_aex(effect, action, step);
            }
            if edit {
                let time = |effect: &PrimPath| self.time_of(effect);
                let stage = self.document.stage();
                let edits = bae_ui_motion::effects::picked_colors(stage, before, &time);
                self.join_step(edits, step);
            }
        }
        outcome
    }

    /// The current time of the composition `effect` is in.
    fn time_of(&self, effect: &PrimPath) -> bae_model::Time {
        let stage = self.document.stage();
        let is_comp = |p: &PrimPath| {
            let comp = &bae_model::PrimType::COMP;
            stage.prim(p).is_some_and(|prim| prim.is_a(comp))
        };
        let session = self.app.resource::<bae_ui_motion::SharedSession>();
        (effect.ancestors().find(is_comp).zip(session))
            .map(|(comp, session)| session.lock().time(&comp))
            .unwrap_or_default()
    }

    /// Applies `edits` that follow a change of the user's, in its undo `step`
    /// (`None`: no step of the user's).
    fn join_step(&mut self, edits: Vec<serde_json::Value>, step: Option<UndoGroup>) {
        if edits.is_empty() {
            return;
        }
        let mut params = serde_json::json!({"edits": edits});
        match step {
            Some(step) => params[UNDO_GROUP] = serde_json::json!(step),
            None => params[BY_ITSELF] = true.into(),
        }
        let inv = Invocation::with_params("attr.set_many", params);
        if let Outcome::Failed(e) = self.document.run(&inv) {
            tracing::warn!("what follows an edit was not applied: {e}");
        }
        if let Some(menu) = &mut self.menu {
            menu.set_undo_state(self.document.undo_state());
        }
    }

    // A custom control can ask for pixels from its EVENT callback, too.
    // Only build the renderer when it actually checks out a frame.
    fn dialog_renderer(&self) -> Option<Box<dyn FnOnce() -> bae_render::Renderer + Send>> {
        let view = self.view.as_ref()?;
        let gpu = view.gpu.clone();
        let sources = self.app.get_registry::<dyn bae_render::SourceProvider>();
        let effects = self.app.get_registry::<dyn bae_render::Effect>();
        let media = self.app.resource::<Arc<bae_media::MediaLibrary>>().cloned();
        Some(Box::new(move || {
            let mut renderer = bae_render::Renderer::new(gpu);
            renderer.yield_to_ui(true);
            if let Some(registry) = effects {
                renderer.sync_effects(&registry);
            }
            if let Some(sources) = sources {
                for e in sources.snapshot().iter() {
                    renderer.providers_mut().register(e.item().clone());
                }
            }
            if let Some(media) = media {
                renderer.set_media_library(media);
            }
            renderer
        }))
    }

    /// Asks the plug-in of `effect` on a thread of its own ([`Question`]); its
    /// answer comes back as an event.
    fn ask_aex(&mut self, effect: PrimPath, action: DialogAction, step: Option<UndoGroup>) {
        let time = self.time_of(&effect);
        let Some(renderer) = self.dialog_renderer() else {
            return;
        };
        let question = Question {
            renderer,
            request: dialog::Request {
                effect,
                time,
                action,
                step,
            },
            stage: self.document.stage().reading_copy(),
            base: self.project_folder(),
            owner: self.owner_window().unwrap_or_default(),
        };
        // A custom control may open a modal editor on mouse-up. Keep the order
        // within each effect type while other effects keep drawing and responding.
        let name = question
            .stage
            .prim(&question.request.effect)
            .and_then(|prim| prim.value("match_name")?.as_str())
            .unwrap_or_default()
            .to_owned();
        let now = std::time::Instant::now();
        self.aex_questions
            .retain(|key, q| key == &name || now.duration_since(q.last).as_secs() < 120);
        let questions = self.aex_questions.entry(name).or_insert_with(|| {
            let (send, receive) = std::sync::mpsc::channel();
            let proxy = self.proxy.clone();
            let started = std::thread::Builder::new()
                .name("bae-aex-questions".into())
                .spawn(move || answer(&receive, &proxy));
            if let Err(e) = started {
                tracing::warn!("AE plug-ins do not hear of changes: {e}");
            }
            Questions { send, last: now }
        });
        questions.last = now;
        let _ = questions.send.send(question);
    }

    /// The window a plug-in's own one belongs to; only Windows has such a thing
    /// between programs. `None`: there is none yet.
    pub(super) fn owner_window(&self) -> Option<usize> {
        let _view = self.view.as_ref()?;
        #[cfg(windows)]
        return dialogs::hwnd(&_view.window).map(|h| h.0 as usize);
        #[cfg(not(windows))]
        Some(0)
    }

    fn project_folder(&self) -> Option<std::path::PathBuf> {
        let folder = self.document.location()?.parent()?;
        Some(folder.to_owned())
    }

    /// What a plug-in answered to a change of the user's.
    pub(super) fn apply_aex_answer(
        &mut self,
        result: Result<dialog::Changes, String>,
        step: Option<UndoGroup>,
    ) {
        #[cfg(windows)]
        if let Some(view) = &self.view {
            dialogs::take_input_again(&view.window);
        }
        let mut control = None;
        let answer = match result {
            Ok(mut changes) => {
                control = changes.take_ui();
                changes.prepare(self.document.stage())
            }
            Err(e) => {
                tracing::warn!("an AE plug-in did not answer a change: {e}");
                None
            }
        };
        if let Some((effect, param, panel, answer)) = control {
            if answer.window
                && let Some(view) = &self.view
            {
                view.window.focus_window();
            }
            drawn::answered(effect, param, panel, Ok(answer));
        }
        let Some(answer) = answer else {
            self.request_redraw();
            return;
        };
        self.join_step(answer.edits, step);
        if !answer.message.is_empty() {
            self.workspace.alert(PendingAlert::new(Alert::ok(
                AlertKind::Info,
                answer.message.as_str(),
            )));
        }
        self.request_redraw();
    }

    pub(super) fn open_aex_dialog(&mut self, params: serde_json::Value) {
        // Effect Controls shows an effect whose plug-in was not asked yet.
        if let Ok(request) = serde_json::from_value::<dialog::Request>(params.clone())
            && request.action.is_quiet()
        {
            self.ask_aex(request.effect, request.action, request.step);
            return;
        }
        if self.aex_dialog {
            self.set_notice(tr("A plug-in dialog is already open.").to_owned());
            return;
        }
        let request: dialog::Request = match serde_json::from_value(params) {
            Ok(request) => request,
            Err(e) => {
                self.set_notice(format!("{} {e}", tr("Plug-in dialog failed.")));
                return;
            }
        };
        let Some(make_renderer) = self.dialog_renderer() else {
            return;
        };
        let Some(owner) = self.owner_window() else {
            self.set_notice(tr("Could not get the parent window for the plug-in.").to_owned());
            return;
        };
        let base = self
            .document
            .location()
            .and_then(|p| p.parent())
            .map(std::path::Path::to_owned);
        let stage = self.document.stage();
        let snapshot = stage.snapshot_reader();
        let proxy = self.proxy.clone();
        #[cfg(windows)]
        let name = dialog::plugin_name(stage, &request.effect).unwrap_or_default();
        let started = std::thread::Builder::new()
            .name("bae-aex-dialog".into())
            .spawn(move || {
                #[cfg(windows)]
                let watch = win_stuck::Watch::default();
                let result = snapshot().map_err(|e| e.to_string()).and_then(|stage| {
                    let mut popup = None;
                    dialog::run(
                        &stage,
                        request,
                        owner,
                        |pid| {
                            popup = watch_editor(pid, owner);
                            #[cfg(windows)]
                            watch.start(pid, name);
                        },
                        make_renderer,
                        base,
                    )
                });
                let _ = proxy.send_event(UserEvent::AexDialog(Box::new(result)));
            });
        match started {
            Ok(_) => {
                self.aex_dialog = true;
                self.set_notice(tr("Opening plug-in dialog…").to_owned());
            }
            Err(e) => self.set_notice(format!("{} {e}", tr("Plug-in dialog failed."))),
        }
    }

    pub(super) fn finish_aex_dialog(
        &mut self,
        event_loop: &ActiveEventLoop,
        result: Result<dialog::Changes, String>,
    ) {
        self.aex_dialog = false;
        if let Some(view) = &self.view {
            #[cfg(windows)]
            dialogs::take_input_again(&view.window);
            view.window.focus_window();
            if view.status.notice == tr("Opening plug-in dialog…") {
                self.set_notice(String::new());
            }
        }
        match result {
            Ok(changes) => {
                let Some(changes) = changes.prepare(self.document.stage()) else {
                    self.set_notice(tr("The effect or its layer was deleted. Plug-in changes were not applied.").to_owned());
                    self.request_redraw();
                    return;
                };
                if changes.edits.is_empty() {
                    // A plug-in can return success both on Cancel and when its
                    // external editor never appeared. Do not claim either.
                    if changes.message.is_empty() {
                        self.set_notice(tr("The plug-in returned no changes.").to_owned());
                    }
                } else {
                    let before = self.document.stage().revision();
                    self.dispatch(
                        event_loop,
                        Invocation::with_params(
                            "attr.set_many",
                            serde_json::json!({"edits":changes.edits}),
                        ),
                    );
                    // Leave the command's lock or read-only error visible on failure.
                    if let Some(name) = changes.conflict
                        && self.document.stage().revision() != before
                    {
                        self.set_notice(tr("Someone else also changed “{parameter}”. The plug-in value was applied.").replace("{parameter}",&name));
                    }
                }
                if !changes.message.is_empty() {
                    self.workspace.alert(PendingAlert::new(Alert::ok(
                        AlertKind::Info,
                        changes.message.as_str(),
                    )));
                }
            }
            Err(e) => self.workspace.alert(PendingAlert::new(Alert::ok(
                AlertKind::Error,
                format!("{} {e}", tr("Plug-in dialog failed.")),
            ))),
        }
        self.request_redraw();
    }
}

/// Asks one effect type its questions in order.
fn answer(questions: &std::sync::mpsc::Receiver<Question>, proxy: &Proxy) {
    let mut waiting = std::collections::VecDeque::new();
    while let Some(question) = waiting.pop_front().or_else(|| questions.recv().ok()) {
        waiting.extend(questions.try_iter());
        // A later one about the same effect says which controls to show too.
        let later = |q: &Question| {
            q.request.effect == question.request.effect
                && !matches!(q.request.action, DialogAction::Event(_))
        };
        if question.request.action == DialogAction::Update && waiting.iter().any(later) {
            continue;
        }
        let step = question.request.step;
        let control = match question.request.action {
            DialogAction::Event(event) => {
                Some((question.request.effect.clone(), event.param, event.panel))
            }
            _ => None,
        };
        #[cfg(windows)]
        let (watch, stage) = (win_stuck::Watch::default(), &question.stage);
        #[cfg(windows)]
        let name = dialog::plugin_name(stage, &question.request.effect).unwrap_or_default();
        let mut popup = None;
        let result = dialog::run(
            &question.stage,
            question.request,
            question.owner,
            |pid| {
                popup = watch_editor(pid, question.owner);
                #[cfg(windows)]
                watch.start(pid, name);
            },
            question.renderer,
            question.base,
        );
        drop(popup);
        if let (Err(e), Some((effect, param, panel))) = (&result, control) {
            drawn::answered(effect, param, panel, Err(e.clone()));
        }
        let event = UserEvent::AexAnswer(Box::new(result), step);
        if proxy.send_event(event).is_err() {
            break;
        }
    }
}

/// Dropping the sender ends the watch, including on errors and cancellation.
fn watch_editor(_pid: u32, _owner: usize) -> Option<std::sync::mpsc::Sender<()>> {
    #[cfg(windows)]
    {
        // SAFETY: only the runner answering this gesture gets foreground permission.
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(_pid);
        }
        if _owner != 0 {
            let (send, end) = std::sync::mpsc::channel();
            std::thread::Builder::new()
                .name("bae-editor-window".into())
                .spawn(move || popup::watch(_pid, _owner, end))
                .ok()?;
            return Some(send);
        }
    }
    None
}

#[cfg(windows)]
mod popup {
    use std::sync::mpsc::{Receiver, RecvTimeoutError};
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId,
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowPos, WS_CAPTION, WS_CHILD, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST,
    };

    const FLASH: Duration = Duration::from_millis(1500);

    fn belongs_to(hwnd: HWND, pid: u32) -> bool {
        let mut actual = 0;
        // SAFETY: Windows validates the HWND and writes one process id.
        unsafe {
            let _ = GetWindowThreadProcessId(hwnd, Some(&mut actual));
        }
        pid == actual
    }

    fn raise(hwnd: HWND, above: bool) -> bool {
        let order = if above { HWND_TOPMOST } else { HWND_NOTOPMOST };
        // SAFETY: no pointers or geometry cross the process boundary.
        unsafe {
            SetWindowPos(
                hwnd,
                Some(order),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS,
            )
            .is_ok()
        }
    }

    struct Popup {
        hwnd: HWND,
        pid: u32,
        raised: Option<Instant>,
        tabs: Option<ITaskbarList3>,
    }

    impl Popup {
        fn open(pid: u32, owner: HWND, hwnd: HWND) -> Option<Self> {
            if !belongs_to(hwnd, pid) || !belongs_to(owner, std::process::id()) {
                return None;
            }
            // SAFETY: only query styles and caption length on the runner's window.
            let (style, ex, title) = unsafe {
                (
                    GetWindowLongW(hwnd, GWL_STYLE) as u32,
                    GetWindowLongW(hwnd, GWL_EXSTYLE) as u32,
                    GetWindowTextLengthW(hwnd),
                )
            };
            if style & WS_CHILD.0 != 0
                || ex & WS_EX_TOOLWINDOW.0 != 0
                || title == 0
                || style & WS_CAPTION.0 != WS_CAPTION.0
            {
                return None;
            }
            let raised = (ex & WS_EX_TOPMOST.0 == 0 && raise(hwnd, true)).then(Instant::now);
            // SAFETY: COM is initialized on this thread. Keep the original owner
            // and window styles intact, in particular for modal third-party UIs.
            let tabs = unsafe {
                let list: Option<ITaskbarList3> =
                    CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok();
                list.filter(|list| {
                    if list
                        .HrInit()
                        .and_then(|_| list.RegisterTab(hwnd, owner))
                        .is_err()
                    {
                        return false;
                    }
                    if list.SetTabOrder(hwnd, HWND::default()).is_err() {
                        let _ = list.UnregisterTab(hwnd);
                        return false;
                    }
                    true
                })
            };
            Some(Self {
                hwnd,
                pid,
                raised,
                tabs,
            })
        }

        fn restore(&mut self) {
            if self.raised.take().is_some() && belongs_to(self.hwnd, self.pid) {
                raise(self.hwnd, false);
            }
        }
    }

    impl Drop for Popup {
        fn drop(&mut self) {
            self.restore();
            if let Some(list) = &self.tabs {
                // SAFETY: unregister only the thumbnail this guard registered.
                unsafe {
                    let _ = list.UnregisterTab(self.hwnd);
                }
            }
        }
    }

    pub(super) fn watch(pid: u32, owner: usize, end: Receiver<()>) {
        let tick = Duration::from_millis(125);
        if end.recv_timeout(tick) != Err(RecvTimeoutError::Timeout) {
            return;
        }
        let _com = super::super::win_save::Com::init();
        let mut active: Option<Popup> = None;
        loop {
            let window = bae_platform::unseen::window_of(pid, false, &[]).map(|w| HWND(w.id as _));
            if active.as_ref().map(|p| p.hwnd) != window {
                drop(active.take());
                active = window.and_then(|hwnd| Popup::open(pid, HWND(owner as _), hwnd));
            }
            if let Some(popup) = &mut active
                && popup.raised.is_some_and(|since| since.elapsed() >= FLASH)
            {
                popup.restore();
            }
            if end.recv_timeout(tick) != Err(RecvTimeoutError::Timeout) {
                break;
            }
        }
    }
}
