use std::collections::BTreeSet;

const RESERVED_EXACT: &[&str] = &[
    "PATH", "HOME", "SHELL", "TMPDIR", "ENV", "BASH_ENV", "ZDOTDIR", "IFS", "PS4", "PROMPT_COMMAND",
    "NODE_OPTIONS", "NODE_PATH", "NODE_EXTRA_CA_CERTS", "NODE_TLS_REJECT_UNAUTHORIZED", "PERLLIB",
    "JAVA_TOOL_OPTIONS", "_JAVA_OPTIONS", "JDK_JAVA_OPTIONS", "CLASSPATH", "SSL_CERT_FILE", "SSL_CERT_DIR",
    "REQUESTS_CA_BUNDLE", "CURL_CA_BUNDLE", "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "NO_PROXY",
    "GOFLAGS", "RUSTC_WRAPPER", "RUSTFLAGS", "ESBUILD_BINARY_PATH", "GRPC_PROXY",
    "SSLKEYLOGFILE", "RANDFILE", "HTTPLIB2_CA_CERTS", "GRPC_DEFAULT_SSL_ROOTS_FILE_PATH",
    "FTP_PROXY", "SOCKS_PROXY", "SOCKS4_PROXY", "SOCKS5_PROXY", "WS_PROXY", "WSS_PROXY",
    "NODE_REPL_EXTERNAL_MODULE", "PHPRC", "PHP_INI_SCAN_DIR",
    "GOPATH", "GOROOT", "GOPROXY", "GOENV", "GOBIN", "GOMODCACHE", "GOCACHE", "GOTMPDIR",
    "GOPRIVATE", "GONOSUMDB", "GONOSUMCHECK", "GONOPROXY", "GOINSECURE", "GOSUMDB", "GOTOOLCHAIN",
    "EDITOR", "VISUAL", "PAGER", "BROWSER", "ASKPASS", "WGETRC", "NETRC", "KUBECONFIG",
    "PWD", "OLDPWD", "TMP", "TEMP", "TEMPPREFIX", "DISPLAY", "XAUTHORITY",
    "COMSPEC", "PATHEXT", "SYSTEMROOT", "WINDIR", "USERPROFILE",
    "CC", "CXX", "CPP", "AR", "AS", "NM", "LD", "CFLAGS", "CXXFLAGS", "CPPFLAGS", "LDFLAGS",
    "MAKEFLAGS", "MAKEFILES", "LIBRARY_PATH", "CPATH",
    "AWS_CONFIG_FILE", "AWS_SHARED_CREDENTIALS_FILE", "AWS_CA_BUNDLE", "AZURE_CONFIG_DIR",
];

const RESERVED_PREFIXES: &[&str] = &[
    "DYLD_", "LD_", "NPM_CONFIG_", "YARN_", "PNPM_", "COREPACK_", "BUN_", "DENO_", "PYTHON",
    "PIP_", "UV_", "PERL5", "RUBY", "GEM_", "BUNDLE_", "GIT_", "CARGO_",
    "SSL_", "OPENSSL_", "SSH_", "GNUPG", "GPG_", "PASSWORD_STORE_", "KRB5", "XDG_", "SUDO_",
    "DBUS_", "CURL_", "BASH_", "PERL_", "LUA_", "RUSTC", "RUSTUP", "RUSTDOC", "CGO_",
    "JAVA_", "JDK_", "_JAVA_", "CMAKE_", "PKG_CONFIG", "C_INCLUDE", "CPLUS_INCLUDE",
    "AWS_ENDPOINT_URL", "AWS_CONTAINER_", "AWS_EC2_METADATA", "AWS_WEB_IDENTITY",
    "DOCKER_", "COMPOSE_", "PODMAN_", "KUBE_", "KUBERNETES_", "WEBKIT_INSPECTOR_",
];

const MODEL_PROVIDER_PREFIXES: &[&str] = &[
    "ANTHROPIC", "OPENAI", "AZURE_OPENAI", "GEMINI", "GOOGLE", "GROQ", "MISTRAL", "COHERE",
    "DEEPSEEK", "OLLAMA", "OPENROUTER", "PERPLEXITY", "TOGETHER", "FIREWORKS", "XAI",
    "HUGGINGFACE", "HF", "BEDROCK", "AWS_BEDROCK", "VERTEX", "GOOGLE_VERTEX",
];

pub fn is_valid_env_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    bytes[1..].iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

pub fn is_reserved_env_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    if RESERVED_EXACT.contains(&upper.as_str())
        || RESERVED_PREFIXES.iter().any(|p| upper.starts_with(p))
    {
        return true;
    }
    if upper.starts_with("R_") && upper.contains("PROFILE") {
        return true;
    }
    (upper.ends_with("_BASE_URL") || upper.ends_with("_API_BASE"))
        && MODEL_PROVIDER_PREFIXES
            .iter()
            .any(|p| upper.starts_with(&format!("{p}_")))
}

pub fn validate_mcp_env(env: &[(String, String)], secret_names: &[String]) -> Result<(), String> {
    let mut blocked = BTreeSet::new();
    for (name, value) in env {
        if !is_valid_env_name(name) {
            return Err(format!("invalid environment variable name: {name}"));
        }
        if value.len() > 4096 || value.contains('\0') || value.contains('\n') || value.contains('\r') {
            return Err(format!("invalid environment value for {name}: single line <= 4096 bytes required"));
        }
        if is_reserved_env_name(name) {
            blocked.insert(name.clone());
        }
    }
    for name in secret_names {
        if !is_valid_env_name(name) {
            return Err(format!("invalid secret name: {name}"));
        }
        if is_reserved_env_name(name) {
            blocked.insert(name.clone());
        }
    }
    if !blocked.is_empty() {
        let list: Vec<String> = blocked.into_iter().collect();
        return Err(format!(
            "blocked reserved environment variables: {}",
            list.join(", ")
        ));
    }
    Ok(())
}

pub fn parse_quoted_command_line(raw: &str) -> Result<(String, Vec<String>), String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut escape = false;

    for ch in raw.trim().chars() {
        if escape {
            current.push(ch);
            escape = false;
            in_token = true;
            continue;
        }
        match quote {
            Some('\'') => {
                if ch == '\'' {
                    quote = None;
                } else {
                    current.push(ch);
                }
                in_token = true;
            }
            Some('"') => {
                if ch == '\\' {
                    escape = true;
                } else if ch == '"' {
                    quote = None;
                } else {
                    current.push(ch);
                }
                in_token = true;
            }
            None => {
                if ch == '\\' {
                    escape = true;
                    in_token = true;
                } else if ch == '\'' || ch == '"' {
                    quote = Some(ch);
                    in_token = true;
                } else if ch.is_whitespace() {
                    if in_token {
                        tokens.push(std::mem::take(&mut current));
                        in_token = false;
                    }
                } else {
                    current.push(ch);
                    in_token = true;
                }
            }
            Some(_) => {}
        }
    }
    if escape || quote.is_some() {
        return Err("unterminated quote or escape in command line".into());
    }
    if in_token {
        tokens.push(current);
    }
    let Some(program) = tokens.first().cloned() else {
        return Err("command line is empty".into());
    };
    Ok((program, tokens.into_iter().skip(1).collect()))
}

pub fn format_command_line(program: &str, args: &[String]) -> String {
    std::iter::once(program)
        .chain(args.iter().map(String::as_str))
        .map(quote_arg)
        .collect::<Vec<_>>()
        .join(" ")
}

fn quote_arg(arg: &str) -> String {
    if arg.is_empty() {
        return "''".into();
    }
    if !arg.contains(char::is_whitespace) && !arg.contains(['\'', '"', '\\']) {
        return arg.to_string();
    }
    if !arg.contains('\'') {
        return format!("'{arg}'");
    }
    let escaped = arg.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}