//! Discord ile giriş: yerel 1438 portunda OAuth geri dönüşü ve profil yönetimi.
use crate::events;
use crate::settings;
use crate::util::{now_ms, opt_text, text, truthy, J};
use crate::windows::open_external;
use anyhow::{anyhow, bail, Result};
use axum::extract::Query;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse};
use axum::routing::get;
use axum::{Json, Router};
use parking_lot::Mutex;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use tokio::sync::oneshot;

const GUILD_ID: &str = "1389347091628691556";
pub const INVITE_URL: &str = "https://discord.gg/6dAdB9UCun";
const OAUTH_URL: &str = "https://discord.com/oauth2/authorize?client_id=1413124017753424052&response_type=token&redirect_uri=http%3A%2F%2Flocalhost%3A1438&scope=identify+guilds";
const LANDING: &str = include_str!("../templates/oauth-landing.html");

static ACTIVE: LazyLock<Mutex<Option<tokio::task::JoinHandle<()>>>> = LazyLock::new(|| Mutex::new(None));

pub fn parse_public_flags(flags: u64) -> Vec<J> {
    const TABLE: [(u32, &str, &str, &str); 10] = [
        (0, "staff", "Discord Çalışanı", "staff"), (1, "partner", "Partner Sunucu Sahibi", "partner"), (2, "hypesquad_events", "HypeSquad Events", "events"), (3, "bug_hunter_1", "Bug Hunter Seviye 1", "bughunter1"),
        (6, "bravery", "HypeSquad Bravery", "bravery"), (7, "brilliance", "HypeSquad Brilliance", "brilliance"), (8, "balance", "HypeSquad Balance", "balance"), (9, "early_supporter", "Erken Dönem Destekçisi", "early"),
        (14, "bug_hunter_2", "Bug Hunter Seviye 2", "bughunter2"), (17, "active_dev", "Aktif Geliştirici", "activedev"),
    ];
    TABLE.iter().filter(|(bit, ..)| flags & (1 << bit) != 0).map(|(_, id, name, icon)| json!({"id": id, "name": name, "icon": icon})).collect()
}

async fn discord_get(path: &str, token: &str) -> Result<J> {
    let response = crate::net::client()
        .get(format!("https://discord.com/api/v10{path}"))
        .bearer_auth(token)
        .header("user-agent", "NeptuneMusic/27 (Windows NT 10.0; Win64)")
        .header("accept", "application/json")
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| if e.is_timeout() { anyhow!("Discord bağlantı zaman aşımı.") } else { e.into() })?;
    let status = response.status();
    let body = response.text().await?;
    if !status.is_success() {
        bail!("Discord API hatası: HTTP {} ({body})", status.as_u16());
    }
    serde_json::from_str(&body).map_err(|e| anyhow!("Discord yanıtı çözümlenemedi: {e}"))
}

pub fn profile_from_user(user: &J, logged_in_at: i64) -> J {
    let id = text(user, "id");
    let is_animated = |value: &str| value.starts_with("a_");
    let avatar = text(user, "avatar");
    let banner = text(user, "banner");
    let avatar_url = if avatar.is_empty() {
        let index = (id.parse::<u64>().unwrap_or(0) >> 22) % 6;
        format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
    } else {
        format!("https://cdn.discordapp.com/avatars/{id}/{avatar}.{}?size=256", if is_animated(avatar) { "gif" } else { "png" })
    };
    let banner_url = (!banner.is_empty()).then(|| format!("https://cdn.discordapp.com/banners/{id}/{banner}.{}?size=1024", if is_animated(banner) { "gif" } else { "png" }));
    let banner_color = opt_text(user, "banner_color").or_else(|| user.get("accent_color").and_then(J::as_u64).map(|c| format!("#{c:06x}"))).unwrap_or_else(|| "#1e1f22".to_string());
    let mut badges = parse_public_flags(user.get("public_flags").and_then(J::as_u64).unwrap_or(0));
    if user.get("premium_type").and_then(J::as_i64).unwrap_or(0) > 0 {
        badges.insert(0, json!({"id": "nitro", "name": "Discord Nitro"}));
    }
    let decoration = user.pointer("/avatar_decoration_data/asset").and_then(J::as_str).filter(|a| !a.is_empty()).map(|a| format!("https://cdn.discordapp.com/avatar-decoration-presets/{a}.png?size=256"));
    let username = text(user, "username");
    let disc = text(user, "discriminator");
    json!({
        "id": id, "username": username, "globalName": opt_text(user, "global_name").unwrap_or_else(|| username.to_string()),
        "discriminator": if disc.is_empty() || disc == "0" { J::Null } else { json!(disc) },
        "avatar": user.get("avatar").cloned().unwrap_or(J::Null), "avatarUrl": avatar_url, "avatarDecorationUrl": decoration,
        "banner": user.get("banner").filter(|b| truthy(b)).cloned().unwrap_or(J::Null), "bannerUrl": banner_url, "bannerColor": banner_color,
        "bio": text(user, "bio").chars().take(300).collect::<String>(), "customStatus": text(user, "custom_status"), "pronouns": text(user, "pronouns"), "status": "online",
        "clan": user.pointer("/clan/tag").and_then(J::as_str).filter(|t| !t.is_empty()).map(|t| json!({"tag": t})),
        "hasAvatarDecoration": decoration.is_some(),
        "hasProfileEffect": user.get("profile_effect_id").map(truthy).unwrap_or(false) || user.get("profile_effect").map(truthy).unwrap_or(false),
        "badges": badges, "source": "oauth", "inServer": true, "loggedInAt": logged_in_at,
    })
}

pub fn profile_from_rpc(rpc: &J, existing: &J) -> Result<J> {
    let id = text(rpc, "id");
    if id.is_empty() {
        bail!("Aktif Discord masaüstü istemcisi bulunamadı.");
    }
    let matches = text(existing, "id") == id;
    let keep = |key: &str| -> J {
        if matches {
            existing.get(key).filter(|v| truthy(v)).cloned().unwrap_or(J::Null)
        } else {
            J::Null
        }
    };
    let keep_text = |key: &str, fallback: &str| -> J {
        let v = keep(key);
        if truthy(&v) {
            v
        } else {
            json!(fallback)
        }
    };
    let decoration = keep("avatarDecorationUrl");
    let badges = if matches && existing.get("badges").map(J::is_array).unwrap_or(false) { existing["badges"].clone() } else { J::Array(parse_public_flags(rpc.get("flags").and_then(J::as_u64).unwrap_or(0))) };
    let avatar_url = if truthy(rpc.get("avatar").unwrap_or(&J::Null)) { opt_text(rpc, "avatarUrl").unwrap_or_else(|| crate::presence::avatar_url(rpc)) } else { "https://cdn.discordapp.com/embed/avatars/0.png".to_string() };
    Ok(json!({
        "id": id, "username": rpc.get("username"), "globalName": opt_text(rpc, "globalName").or_else(|| opt_text(rpc, "global_name")).or_else(|| opt_text(rpc, "username")),
        "discriminator": rpc.get("discriminator").filter(|d| truthy(d) && d.as_str() != Some("0")).cloned().unwrap_or(J::Null),
        "avatar": rpc.get("avatar").filter(|a| truthy(a)).cloned().unwrap_or(J::Null), "avatarUrl": avatar_url,
        "banner": keep("banner"), "bannerUrl": keep("bannerUrl"), "bannerColor": keep_text("bannerColor", "#5865F2"), "bio": keep_text("bio", ""), "customStatus": keep_text("customStatus", ""), "pronouns": keep_text("pronouns", ""), "status": keep_text("status", "online"), "clan": keep("clan"),
        "hasAvatarDecoration": truthy(&decoration) || truthy(&keep("hasAvatarDecoration")), "hasProfileEffect": truthy(&keep("hasProfileEffect")),
        "badges": badges, "source": "rpc", "inServer": true, "loggedInAt": now_ms(),
    }))
}

type Outcome = Arc<Mutex<Option<oneshot::Sender<Result<J, String>>>>>;

async fn callback(Query(query): Query<HashMap<String, String>>, outcome: Outcome) -> axum::response::Response {
    let Some(token) = query.get("token").filter(|t| !t.is_empty()) else {
        return (StatusCode::BAD_REQUEST, Json(json!({"ok": false, "error": "Token bulunamadı."}))).into_response();
    };
    let finish = |result: Result<J, String>| {
        if let Some(sender) = outcome.lock().take() {
            let _ = sender.send(result);
        }
    };
    let user = match discord_get("/users/@me", token).await {
        Ok(user) => user,
        Err(e) => {
            finish(Err(e.to_string()));
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"ok": false, "error": e.to_string()}))).into_response();
        }
    };
    let member = match discord_get("/users/@me/guilds", token).await {
        Ok(guilds) => guilds.as_array().map(|list| list.iter().any(|g| text(g, "id") == GUILD_ID)).unwrap_or(false),
        Err(e) => {
            log::warn!("[discord-oauth] Sunucu listesi kontrol edilirken hata: {e}");
            false
        }
    };
    if !member {
        finish(Err(format!("Discord sunucumuzda (Neptune #opensrc) bulunamadınız. Giriş yapabilmek için lütfen sunucumuza katılın: {INVITE_URL}")));
        return (StatusCode::FORBIDDEN, Json(json!({"ok": false, "notInGuild": true, "error": "Neptune Discord sunucusunda (Neptune #opensrc) bulunamadınız."}))).into_response();
    }
    finish(Ok(profile_from_user(&user, now_ms())));
    Json(json!({"ok": true, "username": user.get("username")})).into_response()
}

async fn start_oauth_login() -> Result<J> {
    if let Some(old) = ACTIVE.lock().take() {
        old.abort();
    }
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 1438)).await.map_err(|e| anyhow!("Yerel kimlik doğrulama sunucusu başlatılamadı (Port 1438 kullanımda olabilir): {e}"))?;
    let (tx, rx) = oneshot::channel();
    let outcome: Outcome = Arc::new(Mutex::new(Some(tx)));
    let router = Router::new()
        .route("/api/callback", get({
            let outcome = outcome.clone();
            move |query| callback(query, outcome.clone())
        }))
        .fallback(|| async { Html(LANDING) });
    *ACTIVE.lock() = Some(tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    }));
    open_external(OAUTH_URL);
    let result = tokio::time::timeout(std::time::Duration::from_secs(180), rx).await;
    // Tarayıcı yanıtı alabilsin diye sunucu kısa süre daha açık kalır.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    if let Some(server) = ACTIVE.lock().take() {
        server.abort();
    }
    match result {
        Ok(Ok(Ok(profile))) => Ok(profile),
        Ok(Ok(Err(message))) => bail!("{message}"),
        Ok(Err(_)) => bail!("Discord giriş işlemi yarıda kesildi."),
        Err(_) => bail!("Discord giriş işlemi zaman aşımına uğradı (180 saniye)."),
    }
}

fn notify(profile: J) {
    events::main("discordAuth:changed", profile);
}

pub async fn dispatch(channel: &str, arg: &J) -> Result<J> {
    match channel {
        "discordAuth:getProfile" => {
            let s = settings::get_all();
            Ok(json!({
                "auth": s.get("discordAuth"), "rpcUser": crate::presence::connected_user(), "customBio": s.get("discordCustomBio"),
                "settings": crate::util::pick(&s, &["askLoginOnStartup", "discordShowProfileCard", "discordShowBanner", "discordShowBio", "discordShowBadges"]),
            }))
        }
        "discordAuth:loginOAuth" => {
            let profile = start_oauth_login().await?;
            settings::update(&json!({"discordAuth": profile}));
            notify(profile.clone());
            Ok(profile)
        }
        "discordAuth:getOAuthInfo" => Ok(json!({"oauthUrl": OAUTH_URL, "inviteUrl": INVITE_URL, "guildId": GUILD_ID})),
        "discordAuth:openInvite" => {
            open_external(INVITE_URL);
            Ok(json!(true))
        }
        "discordAuth:loginRpc" => {
            let user = crate::presence::ensure_connected(4000).await;
            if !truthy(&user) {
                bail!("Aktif Discord masaüstü istemcisi bulunamadı. Lütfen Discord masaüstü uygulamasının bilgisayarınızda açık olduğundan emin olun veya \"Discord ile Giriş Yap\" butonunu kullanın.");
            }
            let profile = profile_from_rpc(&user, &settings::get("discordAuth"))?;
            settings::update(&json!({"discordAuth": profile}));
            notify(profile.clone());
            Ok(profile)
        }
        "discordAuth:logout" => {
            settings::update(&json!({"discordAuth": null}));
            notify(J::Null);
            Ok(json!(true))
        }
        "discordAuth:updateCustomBio" => {
            let bio: String = arg.as_str().unwrap_or("").chars().take(300).collect();
            settings::update(&json!({"discordCustomBio": bio}));
            notify(settings::get("discordAuth"));
            Ok(json!(true))
        }
        "discordAuth:updateCustomStatus" | "discordAuth:updateCustomPronouns" => {
            let mut auth = settings::get("discordAuth");
            if truthy(&auth) {
                let (key, limit) = if channel.ends_with("Status") { ("customStatus", 128) } else { ("pronouns", 40) };
                auth[key] = json!(arg.as_str().unwrap_or("").chars().take(limit).collect::<String>());
                settings::update(&json!({"discordAuth": auth}));
                notify(auth);
            }
            Ok(json!(true))
        }
        _ => bail!("Bilinmeyen Discord işlemi."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rozet_bayraklari() {
        let badges = parse_public_flags((1 << 6) | (1 << 17));
        assert_eq!(badges.len(), 2);
        assert_eq!(badges[0]["id"], "bravery");
        assert_eq!(badges[1]["id"], "active_dev");
    }

    #[test]
    fn oauth_profili() {
        let user = json!({"id": "4194304", "username": "u", "avatar": "a_x", "banner": "b", "accent_color": 255, "premium_type": 2, "public_flags": 1, "clan": {"tag": "NP"}});
        let p = profile_from_user(&user, 5);
        assert_eq!(p["avatarUrl"], "https://cdn.discordapp.com/avatars/4194304/a_x.gif?size=256");
        assert_eq!(p["bannerUrl"], "https://cdn.discordapp.com/banners/4194304/b.png?size=1024");
        assert_eq!(p["bannerColor"], "#0000ff");
        assert_eq!(p["badges"][0]["id"], "nitro");
        assert_eq!(p["globalName"], "u");
        assert_eq!(p["clan"]["tag"], "NP");
        let q = profile_from_user(&json!({"id": "4194304", "username": "u"}), 5);
        assert_eq!(q["avatarUrl"], "https://cdn.discordapp.com/embed/avatars/1.png");
        assert_eq!(q["bannerColor"], "#1e1f22");
    }

    #[test]
    fn rpc_profili_ayni_kullanicinin_bilgilerini_korur() {
        let existing = json!({"id": "1", "bio": "merhaba", "bannerColor": "#111111", "badges": [{"id": "x"}]});
        let p = profile_from_rpc(&json!({"id": "1", "username": "u"}), &existing).unwrap();
        assert_eq!(p["bio"], "merhaba");
        assert_eq!(p["badges"][0]["id"], "x");
        let q = profile_from_rpc(&json!({"id": "2", "username": "u", "flags": 2}), &existing).unwrap();
        assert_eq!(q["bio"], "");
        assert_eq!(q["bannerColor"], "#5865F2");
        assert_eq!(q["badges"][0]["id"], "partner");
        assert!(profile_from_rpc(&json!({}), &J::Null).is_err());
    }
}
