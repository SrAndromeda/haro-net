//! Server-rendered admin panel (0030 §3): plain HTML forms, no JS required.
//!
//! Auth is the shared admin key exchanged for an HMAC-based session cookie. SameSite=Strict keeps
//! the forms safe from cross-site posts; the panel is LAN-only in v1.

use axum::Form;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use sha2::Sha256;

use crate::Registry;
use crate::store::Outcome;

type HmacSha256 = Hmac<Sha256>;

const COOKIE: &str = "haro_admin";

fn session_token(admin_key: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(admin_key.as_bytes()).expect("hmac any key");
    mac.update(b"haro-admin-session-v1");
    hex::encode(mac.finalize().into_bytes())
}

fn cookie_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .filter_map(|part| part.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map(|(_, value)| value.to_owned())
}

pub fn authed(headers: &HeaderMap, admin_key: &str) -> bool {
    match cookie_token(headers) {
        Some(token) => token == session_token(admin_key),
        None => false,
    }
}

fn esc(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

fn age(seconds: u64) -> String {
    if seconds == 0 {
        return "nunca".to_owned();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let delta = now.saturating_sub(seconds);
    match delta {
        0..=90 => "ahora".to_owned(),
        d if d < 3600 => format!("hace {} min", d / 60),
        d if d < 86_400 => format!("hace {} h", d / 3600),
        d => format!("hace {} d", d / 86_400),
    }
}

const STYLE: &str = "<style>\
body{font-family:system-ui,sans-serif;max-width:60rem;margin:2rem auto;padding:0 1rem;color:#222}\
h1{font-size:1.4rem}h2{font-size:1.1rem;margin-top:2rem}\
table{border-collapse:collapse;width:100%;font-size:.9rem}\
th,td{text-align:left;padding:.4rem .5rem;border-bottom:1px solid #ddd;vertical-align:middle}\
tr.pending{background:#fff8e1}\
input,select,button{font:inherit;padding:.25rem .4rem}\
input[type=text]{width:9rem}\
.error{color:#b00020}.muted{color:#666;font-size:.85rem}\
</style>";

fn page(title: &str, body: &str) -> Response {
    let html = format!(
        "<!doctype html><html lang=\"es\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>{title} · haro-net</title>{STYLE}</head><body>{body}</body></html>",
        title = esc(title)
    );
    Html(html).into_response()
}

pub async fn login_page(State(registry): State<Registry>, headers: HeaderMap) -> Response {
    if authed(&headers, registry.admin_key()) {
        return Redirect::to("/admin").into_response();
    }
    page(
        "Entrar",
        "<h1>haro-net · registry</h1>\
         <form method=\"post\" action=\"/admin/login\">\
         <label>Clave de administración <input type=\"password\" name=\"key\" autofocus></label> \
         <button type=\"submit\">Entrar</button></form>\
         <p class=\"muted\">La clave está en el TOML del registry (<code>admin_key</code>).</p>",
    )
}

#[derive(Debug, Deserialize)]
pub struct LoginForm {
    pub key: String,
}

pub async fn login(State(registry): State<Registry>, Form(form): Form<LoginForm>) -> Response {
    if form.key != registry.admin_key() {
        tracing::warn!("failed admin login");
        return page(
            "Entrar",
            "<h1>haro-net · registry</h1>\
             <p class=\"error\">Clave incorrecta.</p>\
             <form method=\"post\" action=\"/admin/login\">\
             <label>Clave <input type=\"password\" name=\"key\" autofocus></label> \
             <button type=\"submit\">Entrar</button></form>",
        );
    }
    let cookie = format!(
        "{COOKIE}={}; Path=/; HttpOnly; SameSite=Strict; Max-Age=43200",
        session_token(registry.admin_key())
    );
    ([(header::SET_COOKIE, cookie)], Redirect::to("/admin")).into_response()
}

pub async fn logout() -> Response {
    (
        [(
            header::SET_COOKIE,
            format!("{COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0"),
        )],
        Redirect::to("/admin/login"),
    )
        .into_response()
}

pub async fn index(State(registry): State<Registry>, headers: HeaderMap) -> Response {
    if !authed(&headers, registry.admin_key()) {
        return Redirect::to("/admin/login").into_response();
    }

    let store = registry.store().lock().await;
    let state = store.state();

    let mut hubs = String::from(
        "<h2>Hubs</h2><table><tr><th>id</th><th>nombre</th><th>url</th><th>devices</th>\
         <th>visto</th><th>versión</th></tr>",
    );
    for hub in state.hubs.values() {
        let load = state
            .devices
            .values()
            .filter(|d| d.hub_id == hub.id)
            .count();
        hubs.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><code>{}</code></td><td>{load}</td>\
             <td>{}</td><td>{}</td></tr>",
            esc(&hub.id),
            esc(&hub.name),
            esc(&hub.url),
            age(hub.last_seen),
            esc(&hub.version),
        ));
    }
    hubs.push_str("</table>");

    let mut devices = String::from(
        "<h2>Dispositivos</h2><table><tr><th>id</th><th>nombre</th><th>sala</th><th>hub</th>\
         <th>fw</th><th></th></tr>",
    );
    for device in state.devices.values() {
        // One form per row, referenced with the `form` attribute so it can span table cells.
        let form_id = format!("d-{}", esc(&device.id));
        let mut options = String::new();
        for hub in state.hubs.values() {
            options.push_str(&format!(
                "<option value=\"{}\"{}>{}</option>",
                esc(&hub.id),
                if hub.id == device.hub_id {
                    " selected"
                } else {
                    ""
                },
                esc(&hub.id),
            ));
        }
        devices.push_str(&format!(
            "<tr class=\"{cls}\">\
             <td><form id=\"{form_id}\" method=\"post\" action=\"/admin/devices/{id}\"></form>\
               <code>{id}</code></td>\
             <td><input form=\"{form_id}\" type=\"text\" name=\"name\" value=\"{name}\" \
               placeholder=\"pendiente\"></td>\
             <td><input form=\"{form_id}\" type=\"text\" name=\"room\" value=\"{room}\" \
               placeholder=\"—\"></td>\
             <td><select form=\"{form_id}\" name=\"hub_id\">{options}</select></td>\
             <td class=\"muted\">{fw}</td>\
             <td><button form=\"{form_id}\" type=\"submit\" name=\"action\" value=\"save\">\
               Guardar</button>\
               <button form=\"{form_id}\" type=\"submit\" name=\"action\" value=\"delete\" \
                 onclick=\"return confirm('¿Borrar {id}? Su PSK dejará de valer.')\">Borrar</button>\
             </td></tr>",
            cls = if device.pending { "pending" } else { "" },
            id = esc(&device.id),
            name = esc(&device.name),
            room = esc(&device.room),
            fw = esc(&device.fw),
        ));
    }
    devices.push_str("</table>");

    let body = format!(
        "<h1>haro-net · registry</h1>\
         <p class=\"muted\">{} dispositivos · {} hubs · config v{} · \
         <form method=\"post\" action=\"/admin/logout\" style=\"display:inline\">\
         <button type=\"submit\">Salir</button></form></p>\
         <p class=\"muted\">Un dispositivo «pendiente» se enroló solo y aún no tiene nombre. \
         Borrar uno revoca su clave: al volver a arrancar pedirá una nueva.</p>\
         {devices}{hubs}",
        state.devices.len(),
        state.hubs.len(),
        state.config_version,
    );
    page("Admin", &body)
}

#[derive(Debug, Deserialize)]
pub struct DeviceForm {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub room: String,
    #[serde(default)]
    pub hub_id: String,
    #[serde(default)]
    pub action: String,
}

pub async fn update_device(
    State(registry): State<Registry>,
    Path(device_id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<DeviceForm>,
) -> Response {
    if !authed(&headers, registry.admin_key()) {
        return Redirect::to("/admin/login").into_response();
    }
    let mut store = registry.store().lock().await;
    let result = if form.action == "delete" {
        store
            .delete_device(&device_id)
            .map(|outcome| (outcome, "borrado"))
    } else {
        store
            .update_device(
                &device_id,
                Some(&form.name),
                Some(&form.room),
                (!form.hub_id.is_empty()).then_some(form.hub_id.as_str()),
            )
            .map(|outcome| (outcome, "guardado"))
    };
    match result {
        Ok((Outcome::Updated, what)) => {
            tracing::info!(device_id = %device_id, "admin: {what}");
            Redirect::to("/admin").into_response()
        }
        Ok((Outcome::NotFound, _)) => {
            (StatusCode::NOT_FOUND, "dispositivo desconocido").into_response()
        }
        Ok(_) => (StatusCode::CONFLICT, "no se pudo aplicar el cambio").into_response(),
        Err(err) => {
            tracing::warn!(error = %err, "admin: update failed");
            (StatusCode::INTERNAL_SERVER_ERROR, "no se pudo guardar").into_response()
        }
    }
}

/// `GET /` → the panel.
pub async fn root() -> Redirect {
    Redirect::to("/admin")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_html() {
        assert_eq!(esc("<b>a&b</b>"), "&lt;b&gt;a&amp;b&lt;/b&gt;");
        assert_eq!(esc("\"x'"), "&quot;x&#39;");
    }

    #[test]
    fn session_token_is_stable_and_key_dependent() {
        assert_eq!(session_token("a"), session_token("a"));
        assert_ne!(session_token("a"), session_token("b"));
    }
}
