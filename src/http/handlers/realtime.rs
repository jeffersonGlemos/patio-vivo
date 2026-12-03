use laravel::inertia::{self, Page, props};

pub const TICKS: u32 = 10;

pub async fn show() -> Page {
    inertia::render("Realtime", props! { ticks => TICKS })
}
