//! Run with --features tcp --example vivitek_power -- 192.168.1.21:23.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use display_control::{vivitek::VivitekProjector, DisplayBackend};
    let address = std::env::args()
        .nth(1)
        .ok_or("provide IP-or-hostname:port")?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let mut projector = VivitekProjector::open(address).await?;
            println!("{:?}", projector.information()?);
            println!("{:?}", projector.query_power_state().await?);
            projector.close().await
        })?;
    Ok(())
}
