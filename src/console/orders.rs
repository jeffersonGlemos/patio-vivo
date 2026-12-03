use laravel::console::{Console, command};

use crate::actions::orders;
use crate::support::lang::{Locale, trans};
use crate::workflows::FulfillOrder;

/// Gera pedidos com produtos em estoque e inicia o atendimento de cada um.
#[command("orders:create")]
pub async fn create(
    /// Armazém de origem: WH-A, WH-B ou WH-C.
    #[arg(default_value = "WH-A")]
    warehouse: String,
    /// Quantos pedidos gerar.
    #[arg(long, default_value_t = 1)]
    count: u32,
    console: &mut Console,
) -> laravel::Result<()> {
    for _ in 0..count {
        let id = orders::random(&warehouse).await?;
        FulfillOrder { order_id: id }
            .start()
            .unique(format!("orders.{id}"))
            .await?;
        let code = format!("PED-{id:05}");
        console.line(trans(
            Locale::app(),
            "console.order_received",
            &[("order", &code), ("warehouse", &warehouse)],
        ));
    }
    console.info(trans(Locale::app(), "console.orders_started", &[]));

    Ok(())
}
