use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use lettre::message::{header::ContentType, Attachment, Mailbox, Message, MultiPart, SinglePart};
use oauth2::{
    basic::BasicClient, AuthType, AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken,
    PkceCodeChallenge, RedirectUrl, RefreshToken, Scope, TokenResponse, TokenUrl,
};
use reqwest::{blocking::Client, Url};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, BufRead, BufReader, IsTerminal, Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const SCOPE: &str = "https://www.googleapis.com/auth/gmail.send";
const AUTH: &str = "https://accounts.google.com/o/oauth2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const SEND: &str = "https://gmail.googleapis.com/gmail/v1/users/me/messages/send";

#[derive(Deserialize)]
struct Desktop {
    installed: App,
}

#[derive(Deserialize, Serialize)]
struct App {
    client_id: String,
    client_secret: String,
    auth_uri: String,
    token_uri: String,
}

#[derive(Deserialize, Serialize)]
struct Profile {
    app: App,
    recipient: String,
    refresh: String,
    scope: String,
}

#[cfg(windows)]
fn entry() -> Result<keyring::Entry> {
    Ok(keyring::Entry::new(
        "dotmail-automation",
        "rust-gmail-send-v1",
    )?)
}

#[cfg(windows)]
fn save(p: &Profile) -> Result<()> {
    entry()?.set_password(&serde_json::to_string(p)?)?;
    Ok(())
}

#[cfg(windows)]
fn load() -> Result<Profile> {
    Ok(serde_json::from_str(&entry()?.get_password()?)?)
}

#[cfg(windows)]
pub fn remove() -> Result<()> {
    entry()?.delete_credential()?;
    Ok(())
}

#[cfg(not(windows))]
fn save(_: &Profile) -> Result<()> {
    bail!("Windows only")
}
#[cfg(not(windows))]
fn load() -> Result<Profile> {
    bail!("Windows only")
}
#[cfg(not(windows))]
pub fn remove() -> Result<()> {
    bail!("Windows only")
}

fn http() -> Result<Client> {
    Ok(Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(25))
        .build()?)
}

fn address(input: &str) -> Result<Mailbox> {
    ensure!(!input.contains(['<', '>', ',', ';', '\r', '\n', ' ']));
    Ok(Mailbox::new(None, input.parse()?))
}

fn callback(listener: TcpListener, state: &str) -> Result<String> {
    listener.set_nonblocking(true)?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(180) {
        let mut stream = match listener.accept() {
            Ok((s, _)) => s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(3)))?;
        let mut request = String::new();
        BufReader::new(&stream).take(8192).read_line(&mut request)?;
        ensure!(request.starts_with("GET /?") && request.ends_with("\r\n"));
        let path = request.split_whitespace().nth(1).context("callback")?;
        let url = Url::parse(&format!("http://127.0.0.1{path}"))?;
        let field = |name: &str| {
            url.query_pairs()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.into_owned())
        };
        ensure!(field("state").as_deref() == Some(state));
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nReturn to the terminal.");
        return field("code").context("consent not completed");
    }
    bail!("consent timeout")
}

fn check_scope(scopes: Option<&Vec<Scope>>) -> Result<()> {
    if let Some(s) = scopes {
        ensure!(s.len() == 1 && s[0].as_str() == SCOPE);
    }
    Ok(())
}

// A supplied or previously saved address is a suggestion, never permission to send.
fn confirm_recipient(
    input: &mut impl BufRead,
    output: &mut impl Write,
    suggested: Option<&str>,
) -> Result<String> {
    if let Some(value) = suggested {
        address(value).context("invalid suggested Dotmail address")?;
        write!(output, "Your verified Dotmail address [{value}] (Enter to confirm, or type another): ")?;
    } else {
        write!(output, "Your verified Dotmail address: ")?;
    }
    output.flush()?;
    let mut line = String::new();
    ensure!(input.read_line(&mut line)? != 0, "address confirmation cancelled");
    let entered = line.trim_end_matches(['\r', '\n']).trim();
    let recipient = if entered.is_empty() {
        suggested.context("Dotmail address is required")?
    } else {
        entered
    };
    address(recipient).context("invalid Dotmail address")?;
    Ok(recipient.to_owned())
}

pub fn setup(path: &Path, suggested: Option<&str>) -> Result<()> {
    ensure!(cfg!(windows));
    let app = serde_json::from_slice::<Desktop>(&fs::read(path)?)?.installed;
    ensure!(app.auth_uri == AUTH && app.token_uri == TOKEN);
    // A new setup requires a real interactive confirmation; a pipe cannot approve it.
    let stdin = io::stdin();
    ensure!(stdin.is_terminal(), "run setup in an interactive terminal");
    // Prefer an address identified by the current assistant. If absent, reuse the
    // locally confirmed recipient (if available), without displaying any secret.
    let prior = if suggested.is_none() {
        load().ok().map(|profile| profile.recipient)
    } else {
        None
    };
    let default = suggested.or(prior.as_deref());
    let recipient = confirm_recipient(&mut stdin.lock(), &mut io::stdout().lock(), default)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let client = BasicClient::new(ClientId::new(app.client_id.clone()))
        .set_auth_type(AuthType::RequestBody)
        .set_client_secret(ClientSecret::new(app.client_secret.clone()))
        .set_auth_uri(AuthUrl::new(AUTH.into())?)
        .set_token_uri(TokenUrl::new(TOKEN.into())?)
        .set_redirect_uri(RedirectUrl::new(format!(
            "http://{}/",
            listener.local_addr()?
        ))?);
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let (url, state) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new(SCOPE.into()))
        .set_pkce_challenge(challenge)
        .add_extra_param("access_type", "offline")
        .add_extra_param("prompt", "consent")
        .url();
    webbrowser::open(url.as_str())?;
    let code = callback(listener, state.secret())?;
    let token = client
        .exchange_code(AuthorizationCode::new(code))
        .set_pkce_verifier(verifier)
        .request(&http()?)?;
    check_scope(token.scopes())?;
    let refresh = token
        .refresh_token()
        .context("missing refresh")?
        .secret()
        .clone();
    save(&Profile {
        app,
        recipient,
        refresh,
        scope: SCOPE.into(),
    })?;
    println!("Send-only profile saved in Windows Credential Manager");
    Ok(())
}

fn mime(to: &str, subject: &str, body: &str, files: &[PathBuf]) -> Result<String> {
    ensure!(!subject.contains(['\r', '\n']));
    let builder = Message::builder()
        .from("me <me@localhost.local>".parse()?)
        .to(address(to)?)
        .subject(subject);
    let mut parts = MultiPart::mixed().singlepart(SinglePart::plain(body.to_owned()));
    let mut remaining = 8 * 1024 * 1024;
    for file in files {
        ensure!(file.is_file());
        let name = file
            .file_name()
            .and_then(|x| x.to_str())
            .context("filename")?;
        ensure!(!name.contains(['\r', '\n', '"']));
        let mut bytes = Vec::new();
        fs::File::open(file)?
            .take(remaining + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= remaining);
        remaining -= bytes.len() as u64;
        parts = parts.singlepart(
            Attachment::new(name.into())
                .body(bytes, ContentType::parse("application/octet-stream")?),
        );
    }
    let mut message = builder.multipart(parts)?;
    // Gmail supplies the authenticated sender. Never send a fabricated From field.
    message
        .headers_mut()
        .remove::<lettre::message::header::From>();
    Ok(URL_SAFE_NO_PAD.encode(message.formatted()))
}

fn post(client: &Client, endpoint: &str, access: &str, raw: &str) -> Result<String> {
    let response = client
        .post(endpoint)
        .bearer_auth(access)
        .json(&serde_json::json!({"raw":raw}))
        .send()?;
    ensure!(response.status().as_u16() == 200);
    let response: serde_json::Value = response.json()?;
    Ok(response["id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .context("receipt")?
        .into())
}

fn refresh(client: &Client, p: &mut Profile, endpoint: &str) -> Result<String> {
    ensure!(p.scope == SCOPE);
    let oauth = BasicClient::new(ClientId::new(p.app.client_id.clone()))
        .set_auth_type(AuthType::RequestBody)
        .set_client_secret(ClientSecret::new(p.app.client_secret.clone()))
        .set_token_uri(TokenUrl::new(endpoint.into())?);
    let refresh = RefreshToken::new(p.refresh.clone());
    for attempt in 0..3 {
        match oauth
            .exchange_refresh_token(&refresh)
            .add_scope(Scope::new(SCOPE.into()))
            .request(client)
        {
            Ok(token) => {
                check_scope(token.scopes())?;
                if let Some(next) = token.refresh_token() {
                    p.refresh = next.secret().clone();
                }
                return Ok(token.access_token().secret().clone());
            }
            Err(oauth2::RequestTokenError::Request(_)) if attempt < 2 => {
                thread::sleep(Duration::from_millis(250 << attempt))
            }
            Err(_) => bail!("token refresh failed"),
        }
    }
    bail!("retry budget exhausted")
}

pub fn preflight() -> Result<()> {
    let p = load()?;
    ensure!(p.scope == SCOPE && !p.refresh.is_empty());
    address(&p.recipient)?;
    Ok(())
}

pub fn send(subject: &str, body: &str, files: &[PathBuf]) -> Result<String> {
    let mut p = load()?;
    let raw = mime(&p.recipient, subject, body, files)?;
    let client = http()?;
    let previous = p.refresh.clone();
    let access = refresh(&client, &mut p, TOKEN)?;
    if previous != p.refresh {
        save(&p)?;
    }
    post(&client, SEND, &access, &raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock(status: u16, body: &'static str) -> Result<(String, thread::JoinHandle<String>)> {
        let server = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}/", server.local_addr()?);
        let handle = thread::spawn(move || {
            let (mut socket, _) = server.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut reader = BufReader::new(&socket);
            let mut length = 0;
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
            }
            let mut bytes = vec![0; length];
            reader.read_exact(&mut bytes).unwrap();
            write!(socket,"HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
            String::from_utf8(bytes).unwrap()
        });
        Ok((url, handle))
    }

    #[test]
    fn recipient_confirmation_uses_visible_default_or_manual_input() -> Result<()> {
        use std::io::Cursor;
        let mut output = Vec::new();
        assert_eq!(
            confirm_recipient(&mut Cursor::new(b"\n"), &mut output, Some("dot@example.org"))?,
            "dot@example.org"
        );
        let message = String::from_utf8(output)?;
        assert!(message.contains("dot@example.org") && message.contains("Enter to confirm"));
        assert!(!message.contains("Repeat"));
        assert_eq!(
            confirm_recipient(
                &mut Cursor::new(b"other@example.org\r\n"),
                &mut Vec::new(),
                Some("dot@example.org")
            )?,
            "other@example.org"
        );
        assert_eq!(
            confirm_recipient(&mut Cursor::new(b"manual@example.org\n"), &mut Vec::new(), None)?,
            "manual@example.org"
        );
        assert!(confirm_recipient(&mut Cursor::new(b"\n"), &mut Vec::new(), None).is_err());
        assert!(confirm_recipient(&mut Cursor::new(b""), &mut Vec::new(), Some("dot@example.org")).is_err());
        assert!(confirm_recipient(&mut Cursor::new(b"a@example.org,b@example.org\n"), &mut Vec::new(), None).is_err());
        assert!(confirm_recipient(&mut Cursor::new(b"\n"), &mut Vec::new(), Some("a@example.org,b@example.org")).is_err());
        Ok(())
    }

    #[test]
    fn synthetic_attachment_and_injection() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let file = folder.path().join("demo.txt");
        fs::write(&file, "sample")?;
        let raw = mime("test@example.org", "测试", "hello", &[file])?;
        let message = String::from_utf8(URL_SAFE_NO_PAD.decode(raw)?)?;
        assert!(message.contains("demo.txt") && message.contains("multipart/mixed"));
        assert!(!message.contains("localhost.local"));
        assert!(mime("test@example.org", "x\nBcc: a", "", &[]).is_err());
        assert!(address("a@example.org,b@example.org").is_err());
        Ok(())
    }

    #[test]
    fn refresh_and_post_are_local() -> Result<()> {
        let client = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()?;
        let mut p = Profile {
            app: App {
                client_id: "fixture".into(),
                client_secret: "fixture".into(),
                auth_uri: AUTH.into(),
                token_uri: TOKEN.into(),
            },
            recipient: "test@example.org".into(),
            refresh: "fixture".into(),
            scope: SCOPE.into(),
        };
        let (url, h) = mock(200, r#"{"access_token":"fixture","token_type":"bearer"}"#)?;
        let access = refresh(&client, &mut p, &url)?;
        assert!(h.join().unwrap().contains("gmail.send"));
        let (url, h) = mock(200, r#"{"id":"mock"}"#)?;
        assert_eq!(post(&client, &url, &access, "sample")?, "mock");
        assert!(h.join().unwrap().contains("sample"));
        let (url, h) = mock(503, "{}")?;
        assert!(post(&client, &url, &access, "sample").is_err());
        h.join().unwrap();
        Ok(())
    }

    #[test]
    fn rejects_extra_grant_and_wrong_state() -> Result<()> {
        assert!(check_scope(Some(&vec![Scope::new("other".into())])).is_err());
        let server = TcpListener::bind("127.0.0.1:0")?;
        let mut socket = std::net::TcpStream::connect(server.local_addr()?)?;
        socket.write_all(b"GET /?state=bad&code=fixture HTTP/1.1\r\n\r\n")?;
        assert!(callback(server, "expected").is_err());
        Ok(())
    }
}
