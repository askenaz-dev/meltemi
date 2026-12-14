// SPDX-License-Identifier: Apache-2.0

//! Local stdio MCP access for a Lead Agent and the matching scriptable commands.

use std::error::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use meltemi_client::{rpc::Peer, transport};
use meltemi_proto::{InitializeParams, PROTOCOL_VERSION, PeerInfo, methods};
use serde_json::{Value, json};

/// Runs the private MCP helper. All requests traverse the daemon's specific tool allowlist.
pub async fn serve() -> Result<(), Box<dyn Error>> {
    let token = std::env::var("MELTEMI_LEAD_SESSION_TOKEN")?;
    let endpoint = std::env::var("MELTEMI_LEAD_ENDPOINT")?;
    let (peer, _incoming) = Peer::start(transport::connect(&endpoint).await?);
    // This capability connection never joins the daemon's approval clients.
    let mut output = tokio::io::stdout();
    let mut input = BufReader::new(tokio::io::stdin()).lines();
    while let Some(line) = input.next_line().await? {
        if line.len() > 65_536 {
            return Err("MCP message exceeds 64 KiB".into());
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(request) => request,
            Err(_) => {
                let reply = json!({"jsonrpc":"2.0","id":null,
                    "error":{"code":-32700,"message":"Invalid JSON"}});
                output.write_all(format!("{reply}\n").as_bytes()).await?;
                output.flush().await?;
                continue;
            }
        };
        let Some(id) = request.get("id") else {
            continue;
        };
        let result = match request.get("method").and_then(Value::as_str) {
            Some("initialize") => {
                let version = request
                    .pointer("/params/protocolVersion")
                    .and_then(Value::as_str);
                let version = match version {
                    Some("2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25") => {
                        version.unwrap()
                    }
                    _ => "2025-06-18",
                };
                Ok(
                    json!({"protocolVersion":version,"capabilities":{"tools":{}},
                    "serverInfo":{"name":"meltemi-lead","version":env!("CARGO_PKG_VERSION")}}),
                )
            }
            Some("ping") => Ok(json!({})),
            Some("tools/list") => Ok(json!({"tools": [
                {"name":"delegate","description":"Start one governed Claude Code or Codex worker on an independent task. Use a stable lowercase task ID and a launch profile selected for the worker.",
                    "inputSchema":{"type":"object","required":["task","agent","instruction"],"properties":{
                        "task":{"type":"string"},"agent":{"type":"string"},"instruction":{"type":"string"},
                        "specification":{"type":"object","required":["change","task"],"properties":{
                            "change":{"type":"string"},"task":{"type":"string"},
                            "requirements":{"type":"array","items":{"type":"string","description":"capability/requirement-slug"}}
                        }}
                    }}},
                {"name":"report","description":"Read the status, worktree, commit, and final answer. Optionally wait for workers to finish, up to 25 seconds.",
                    "inputSchema":{"type":"object","properties":{"workerId":{"type":"string"},"waitSeconds":{"type":"integer","minimum":0,"maximum":25}}}},
                {"name":"ask_human","description":"Record a clarification for the human in the Lead Agent session. End your turn to give the human a chance to reply.",
                    "inputSchema":{"type":"object","required":["question"],"properties":{"question":{"type":"string"}}}}
            ]})),
            Some("tools/call") => {
                let params = request.get("params").unwrap_or(&Value::Null);
                let result = peer
                    .request(
                        meltemi_proto::agent_methods::LEAD_TOOL,
                        &json!({
                            "token": token,
                            "name": params.get("name"),
                            "arguments": params.get("arguments").unwrap_or(&Value::Null),
                        }),
                    )
                    .await;
                Ok(match result {
                    Ok(value) => json!({"content":[{"type":"text","text":value.to_string()}]}),
                    Err(error) => {
                        json!({"content":[{"type":"text","text":error.message}],"isError":true})
                    }
                })
            }
            _ => Err(json!({"code":-32601,"message":"Method not found"})),
        };
        let reply = match result {
            Ok(value) => json!({"jsonrpc":"2.0","id":id,"result":value}),
            Err(error) => json!({"jsonrpc":"2.0","id":id,"error":error}),
        };
        output.write_all(format!("{reply}\n").as_bytes()).await?;
        output.flush().await?;
    }
    peer.close();
    Ok(())
}

/// Access the same controls the desktop uses.
pub async fn command(args: &[String]) -> Result<(), Box<dyn Error>> {
    let (method, payload) = match args {
        [verb, project] if verb == "setup" => (
            methods::WORKTREE_SETUP, json!({"projectRoot":project}),
        ),
        [verb, project, action] if verb == "setup" && action == "revoke" => (
            methods::WORKTREE_SETUP, json!({"projectRoot":project,"action":action}),
        ),
        [verb, project, action, fingerprint] if verb == "setup" && action == "trust" => (
            methods::WORKTREE_SETUP, json!({"projectRoot":project,"action":action,"fingerprint":fingerprint}),
        ),
        [verb] if verb == "list" => (methods::LEAD_LIST, json!({})),
        [verb, project, agent, instruction] if verb == "start" => (
            methods::LEAD_START,
            json!({"projectRoot":project,"agent":agent,"instruction":instruction,"detach":true}),
        ),
        [verb, project, session, option] if verb == "stop" && option == "coordinator-only" => (
            methods::LEAD_STOP, json!({"projectRoot":project,"sessionId":session,"keepWorkers":true}),
        ),
        [verb, project, session] if verb == "status" || verb == "stop" => (
            if verb == "status" { methods::LEAD_STATUS } else { methods::LEAD_STOP },
            json!({"projectRoot":project,"sessionId":session}),
        ),
        _ => return Err("Usage: meltemi lead start <project> <claude-profile> <instruction>\n       meltemi lead list\n       meltemi lead status <project> <session-id>\n       meltemi lead stop <project> <session-id> [coordinator-only]\n       meltemi lead setup <project> [trust <fingerprint> | revoke]".into()),
    };
    let endpoint = meltemi_client::paths::endpoint();
    let stream = meltemi_client::bootstrap::connect_or_start(&endpoint).await?;
    let (peer, mut incoming) = Peer::start(stream);
    let drain = tokio::spawn(async move { while incoming.recv().await.is_some() {} });
    peer.request(
        methods::INITIALIZE,
        &InitializeParams {
            protocol_version: PROTOCOL_VERSION,
            client: PeerInfo {
                name: "meltemi-lead".into(),
                version: env!("CARGO_PKG_VERSION").into(),
            },
        },
    )
    .await?;
    let result = peer.request(method, &payload).await?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    peer.close();
    drain.abort();
    Ok(())
}
