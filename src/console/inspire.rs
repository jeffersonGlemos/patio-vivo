use laravel::console::{Console, command};
use laravel::container::Inject;
use laravel::foundation::Inspiring;

/// Exibe uma citação inspiradora.
#[command("inspire")]
async fn inspire(console: &mut Console, inspiring: Inject<Inspiring>) {
    console.line(inspiring.quote());
}
