use laravel::event::Event;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}

/// Published on the public `realtime` channel the moment it's dispatched, without the queue.
#[derive(Event)]
#[event(broadcast(public = "realtime", immediately))]
pub struct RealtimePing {
    pub message: String,
}
