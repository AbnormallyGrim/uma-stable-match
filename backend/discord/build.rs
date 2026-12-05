//! Generates the data service's Discord gRPC code from `proto/discord.proto`, with protox so no
//! `protoc` is needed. The server side is generated too, for the tests' pretend service.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proto = "../../proto/discord.proto";
    println!("cargo:rerun-if-changed={proto}");
    let files = protox::compile([proto], ["../../proto"])?;
    tonic_prost_build::configure()
        .build_client(true)
        .build_server(true)
        .compile_fds(files)?;
    Ok(())
}
