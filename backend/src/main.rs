#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(cmd) = args.first() {
        if cmd == "healthcheck" {
            return synchaven::healthcheck().await;
        }
        // `synchaven openapi` – prints the OpenAPI description, e.g. to generate client types from it
        if cmd == "openapi" {
            println!("{}", synchaven::openapi_json()?);
            return Ok(());
        }
        if let Some(result) = synchaven::run_cli(cmd, &args[1..]).await {
            return result;
        }
    }
    synchaven::run_server().await
}
