use worker::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};

#[derive(Deserialize)]
struct DiscordInteraction {
    #[serde(rename = "type")]
    interaction_type: u8,
    data: Option<InteractionData>,
    token: String,
    id: String,
    application_id: String,
    channel_id: Option<String>,
    guild_id: Option<String>,
    user: Option<DiscordUser>,
    member: Option<DiscordMember>,
}

#[derive(Deserialize)]
struct InteractionData {
    name: String,
    options: Option<Vec<InteractionOption>>,
}

#[derive(Deserialize)]
struct InteractionOption {
    name: String,
    value: String,
}

#[derive(Deserialize)]
struct DiscordUser {
    id: String,
    username: String,
}

#[derive(Deserialize)]
struct DiscordMember {
    user: Option<DiscordUser>,
}

#[derive(Serialize)]
struct DiscordResponse {
    #[serde(rename = "type")]
    response_type: u8,
    data: Option<ResponseData>,
}

#[derive(Serialize)]
struct ResponseData {
    content: String,
    flags: Option<u64>,
}

// Gemini API response structures
#[derive(Deserialize)]
struct GeminiResponse {
    candidates: Vec<GeminiCandidate>,
}

#[derive(Deserialize)]
struct GeminiCandidate {
    content: GeminiContent,
}

#[derive(Deserialize)]
struct GeminiContent {
    parts: Vec<GeminiPart>,
}

#[derive(Deserialize)]
struct GeminiPart {
    text: String,
}

const DISCORD_INTERACTION_PING: u8 = 1;
const DISCORD_INTERACTION_APPLICATION_COMMAND: u8 = 2;
const DISCORD_RESPONSE_PONG: u8 = 1;
const DISCORD_RESPONSE_CHANNEL_MESSAGE_WITH_SOURCE: u8 = 4;

#[event(fetch)]
pub async fn main(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let router = Router::new();

    router
        .post_async("/discord", |req, ctx| async move {
            handle_discord_interaction(req, ctx).await
        })
        .options("/discord", |_req, _ctx| {
            let mut response = Response::ok("")?;
            response.headers_mut().set("Access-Control-Allow-Origin", "*")?;
            response.headers_mut().set("Access-Control-Allow-Methods", "POST, OPTIONS")?;
            response.headers_mut().set("Access-Control-Allow-Headers", "Content-Type, X-Signature-Ed25519, X-Signature-Timestamp")?;
            Ok(response)
        })
        .post("/test", |_req, _ctx| {
            Response::ok("Test endpoint working!")
        })
        .get("/", |_, _| {
            Response::ok("Discord Gemini Bot is running!")
        })
        .get("/discord", |_, _| {
            Response::ok("Discord endpoint is reachable via GET")
        })
        .run(req, env)
        .await
}

async fn verify_discord_signature(
    body: &str,
    signature_header: &str,
    timestamp_header: &str,
    public_key: &str,
) -> Result<bool> {
    // Decode the public key from hex
    let public_key_bytes = hex::decode(public_key)
        .map_err(|e| worker::Error::RustError(format!("Invalid public key format: {}", e)))?;
    
    if public_key_bytes.len() != 32 {
        return Err(worker::Error::RustError("Public key must be 32 bytes".to_string()));
    }
    
    let mut key_array = [0u8; 32];
    key_array.copy_from_slice(&public_key_bytes);
    
    let verifying_key = VerifyingKey::from_bytes(&key_array)
        .map_err(|e| worker::Error::RustError(format!("Invalid public key: {}", e)))?;
    
    // Decode the signature from hex
    let signature_bytes = hex::decode(signature_header)
        .map_err(|e| worker::Error::RustError(format!("Invalid signature format: {}", e)))?;
    
    if signature_bytes.len() != 64 {
        return Err(worker::Error::RustError("Signature must be 64 bytes".to_string()));
    }
    
    let mut sig_array = [0u8; 64];
    sig_array.copy_from_slice(&signature_bytes);
    
    let signature = Signature::from_bytes(&sig_array);
    
    // Create the message to verify (timestamp + body)
    let message = format!("{}{}", timestamp_header, body);
    
    // Verify the signature
    Ok(verifying_key.verify(message.as_bytes(), &signature).is_ok())
}

async fn handle_discord_interaction(mut req: Request, ctx: RouteContext<()>) -> Result<Response> {
    console_log!("=== Discord Request Received ===");
    console_log!("Method: {}", req.method().to_string());
    console_log!("URL: {}", req.url()?.to_string());
    
    // Get required headers for signature verification
    let signature = req.headers().get("X-Signature-Ed25519").ok().flatten();
    let timestamp = req.headers().get("X-Signature-Timestamp").ok().flatten();
    
    console_log!("Signature header: {:?}", signature);
    console_log!("Timestamp header: {:?}", timestamp);
    
    let body = req.text().await?;
    console_log!("Request body: '{}'", body);
    
    // Only verify signature if both headers are present (for actual Discord requests)
    if let (Some(sig), Some(ts)) = (signature, timestamp) {
        console_log!("Verifying Discord signature...");
        
        // Get Discord public key from environment
        let public_key = ctx.env.secret("DISCORD_PUBLIC_KEY")
            .map_err(|_| worker::Error::RustError("DISCORD_PUBLIC_KEY not found in environment".to_string()))?
            .to_string();
        
        // Verify signature
        match verify_discord_signature(&body, &sig, &ts, &public_key).await {
            Ok(true) => {
                console_log!("Signature verification successful");
            }
            Ok(false) => {
                console_log!("Signature verification failed");
                return Response::error("Unauthorized", 401);
            }
            Err(e) => {
                console_log!("Signature verification error: {}", e);
                return Response::error("Unauthorized", 401);
            }
        }
    } else {
        console_log!("No signature headers found - allowing for testing");
    }
    
    // Parse the interaction
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&body) {
        console_log!("Successfully parsed JSON: {}", value);
        
        if let Some(interaction_type) = value.get("type").and_then(|t| t.as_u64()) {
            console_log!("Interaction type: {}", interaction_type);
            
            if interaction_type == 1 {
                // Discord ping - respond with pong
                console_log!("Responding to Discord ping with pong");
                let response_json = json!({"type": 1});
                console_log!("Response JSON: {}", response_json);
                
                let mut response = Response::from_json(&response_json)?;
                response.headers_mut().set("Content-Type", "application/json")?;
                return Ok(response);
            }
        }
    } else {
        console_log!("Failed to parse JSON from body");
        return Response::error("Invalid JSON", 400);
    }
    
    // Try full parsing for actual interactions
    if let Ok(interaction) = serde_json::from_str::<DiscordInteraction>(&body) {
        match interaction.interaction_type {
            DISCORD_INTERACTION_APPLICATION_COMMAND => {
                return handle_slash_command(interaction, &ctx).await;
            }
            _ => {
                console_log!("Unknown interaction type: {}", interaction.interaction_type);
            }
        }
    } else {
        console_log!("Failed to parse as DiscordInteraction");
    }

    // Default response for unknown interactions
    console_log!("Returning default pong response");
    let mut response = Response::from_json(&json!({"type": 1}))?;
    response.headers_mut().set("Content-Type", "application/json")?;
    Ok(response)
}

async fn handle_slash_command(
    interaction: DiscordInteraction,
    ctx: &RouteContext<()>,
) -> Result<Response> {
    let data = interaction.data.ok_or("Missing interaction data")?;
    
    match data.name.as_str() {
        "ask" => {
            let question = data
                .options
                .and_then(|opts| opts.into_iter().find(|opt| opt.name == "question"))
                .map(|opt| opt.value)
                .unwrap_or_else(|| "Hello!".to_string());

            match get_gemini_response(&question, ctx).await {
                Ok(ai_response) => {
                    let response = DiscordResponse {
                        response_type: DISCORD_RESPONSE_CHANNEL_MESSAGE_WITH_SOURCE,
                        data: Some(ResponseData {
                            content: format!("**Question:** {}\n\n**Answer:** {}", question, ai_response),
                            flags: None,
                        }),
                    };
                    Response::from_json(&response)
                }
                Err(e) => {
                    let response = DiscordResponse {
                        response_type: DISCORD_RESPONSE_CHANNEL_MESSAGE_WITH_SOURCE,
                        data: Some(ResponseData {
                            content: format!("**Question:** {}\n\nSorry, I encountered an error: {}", question, e),
                            flags: Some(64),
                        }),
                    };
                    Response::from_json(&response)
                }
            }
        }
        "help" => {
            let response = DiscordResponse {
                response_type: DISCORD_RESPONSE_CHANNEL_MESSAGE_WITH_SOURCE,
                data: Some(ResponseData {
                    content: "Available commands:\n• `/ask <question>` - Ask the AI a question\n• `/help` - Show this help message".to_string(),
                    flags: Some(64),
                }),
            };
            Response::from_json(&response)
        }
        _ => {
            let response = DiscordResponse {
                response_type: DISCORD_RESPONSE_CHANNEL_MESSAGE_WITH_SOURCE,
                data: Some(ResponseData {
                    content: "Unknown command. Use `/help` to see available commands.".to_string(),
                    flags: Some(64),
                }),
            };
            Response::from_json(&response)
        }
    }
}

async fn get_gemini_response(
    prompt: &str,
    ctx: &RouteContext<()>,
) -> Result<String> {
    let gemini_api_key = ctx
        .env
        .secret("GEMINI_API_KEY")
        .map_err(|_| worker::Error::RustError("GEMINI_API_KEY not found in environment".to_string()))?
        .to_string();

    // Gemini API request format
    let payload = json!({
        "contents": [
            {
                "parts": [
                    {
                        "text": prompt
                    }
                ]
            }
        ],
        "generationConfig": {
            "temperature": 0.7,
            "maxOutputTokens": 1000
        }
    });

    // Create the request using worker's Fetch API
    let mut headers = Headers::new();
    headers.set("Content-Type", "application/json")?;

    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(payload.to_string().into()));

    // Gemini API endpoint (using gemini-2.0-flash model)
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.0-flash:generateContent?key={}",
        gemini_api_key
    );

    let request = Request::new_with_init(&url, &init)?;
    let mut response = Fetch::Request(request).send().await?;

    let status = response.status_code();
    if status < 200 || status >= 300 {
        let error_text = response.text().await.unwrap_or_else(|_| "Unknown error".to_string());
        return Err(worker::Error::RustError(format!("Gemini API error ({}): {}", status, error_text)));
    }

    let gemini_response: GeminiResponse = response
        .json()
        .await
        .map_err(|e| worker::Error::RustError(format!("Failed to parse Gemini response: {}", e)))?;

    gemini_response
        .candidates
        .first()
        .and_then(|candidate| candidate.content.parts.first())
        .map(|part| part.text.clone())
        .ok_or_else(|| worker::Error::RustError("No response from Gemini".to_string()))
}