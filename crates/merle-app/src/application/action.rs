use iced::Task;

/// What a page's `update` asks of its parent.
///
/// Every page (and every component inside a page) returns this from `update`,
/// with its own message type `Msg` and its own `Nav` enum of requests only the
/// parent can fulfil (switching screens, changing app-wide state). A page with
/// no such requests uses the never type `!`.
///
/// Tasks a page starts in `Run` must not outlive the page: wrap them with
/// [`Task::abortable`] and keep the [`iced::task::Handle::abort_on_drop`] handle
/// in the page, so dropping the page cancels them instead of delivering their
/// result to whatever page replaced it.
pub(crate) enum Action<Msg, Nav> {
    None,
    Run(Task<Msg>),
    Navigate(Nav),
    #[expect(dead_code, reason = "first emitted by the async session creation")]
    ErrorDialog(String),
}
