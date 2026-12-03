mod warehouse;

use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

pub use warehouse::warehouse;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    // User::factory().count(10).create().await?;

    create!(User::factory() {
        name: "Usuário de Teste",
        email: "test@example.com",
    })
    .await?;

    warehouse().await?;

    Ok(())
}
