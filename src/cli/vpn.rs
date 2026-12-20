use clap::Subcommand;

use crate::api::HtbClient;
use crate::output::{self, OutputFormat};

#[derive(Subcommand)]
pub enum VpnCommand {
    /// Show current VPN connection status
    Status,
    /// List available VPN servers
    List,
    /// Switch VPN server
    Switch {
        /// Server ID
        server_id: u32,
    },
    /// Download .ovpn file
    Download {
        /// Server ID (uses the assigned Labs server if omitted)
        server_id: Option<u32>,
        /// OpenVPN transport protocol
        #[arg(long, default_value = "udp", value_parser = ["udp", "tcp"])]
        protocol: String,
    },
}

pub async fn handle(
    client: &HtbClient,
    cmd: VpnCommand,
    format: OutputFormat,
) -> anyhow::Result<()> {
    match cmd {
        VpnCommand::Status => {
            let status = client.vpn().status().await?;
            if status.is_empty() {
                output::print_message("Not connected to VPN.");
            } else {
                match format {
                    OutputFormat::Json => output::json::print_json(&status),
                    OutputFormat::Table => {
                        for entry in &status {
                            output::print_message(
                                &serde_json::to_string_pretty(entry)
                                    .expect("serde_json::Value always serializes"),
                            );
                        }
                    }
                }
            }
        }

        VpnCommand::List => {
            let connections = client.vpn().connections().await?;
            output::print_list(&connections, format);
        }

        VpnCommand::Switch { server_id } => {
            let resp = client.vpn().switch(server_id).await?;
            if let Some(msg) = &resp.message {
                output::print_message(msg);
            }
            if let Some(server) = &resp.data {
                output::print_message(&format!(
                    "Switched to {} ({} clients)",
                    server.friendly_name, server.current_clients
                ));
            }
        }

        VpnCommand::Download {
            server_id,
            protocol,
        } => {
            let sid = match server_id {
                Some(id) => id,
                None => client
                    .vpn()
                    .connections()
                    .await?
                    .into_iter()
                    .find(|connection| connection.connection_type == "labs")
                    .and_then(|connection| connection.assigned_server.map(|server| server.id))
                    .ok_or_else(|| {
                        anyhow::anyhow!("no assigned Labs VPN server; pass a server ID")
                    })?,
            };
            let bytes = client.vpn().download_ovpn(sid, &protocol).await?;
            let filename = format!("lab-vpn-{sid}-{protocol}.ovpn");
            std::fs::write(&filename, &bytes)?;
            output::print_message(&format!("Downloaded {} ({} bytes)", filename, bytes.len()));
        }
    }
    Ok(())
}
