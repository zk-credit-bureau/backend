use serde::Serialize;

#[derive(Serialize)]
pub struct OpenApiSpec {
    pub openapi: String,
    pub info: ApiInfo,
    pub servers: Vec<ApiServer>,
    pub paths: std::collections::BTreeMap<String, PathItem>,
    pub components: Components,
}

#[derive(Serialize)]
pub struct ApiInfo {
    pub title: String,
    pub description: String,
    pub version: String,
    pub contact: ApiContact,
}

#[derive(Serialize)]
pub struct ApiContact {
    pub name: String,
    pub url: String,
}

#[derive(Serialize)]
pub struct ApiServer {
    pub url: String,
    pub description: String,
}

#[derive(Serialize)]
pub struct PathItem {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub get: Option<Operation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post: Option<Operation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub put: Option<Operation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delete: Option<Operation>,
}

#[derive(Serialize)]
pub struct Operation {
    pub summary: String,
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub security: Option<Vec<std::collections::HashMap<String, Vec<String>>>>,
    pub responses: std::collections::BTreeMap<String, ApiResponse>,
}

#[derive(Serialize)]
pub struct ApiResponse {
    pub description: String,
}

#[derive(Serialize)]
pub struct Components {
    pub security_schemes: std::collections::BTreeMap<String, SecurityScheme>,
}

#[derive(Serialize)]
pub struct SecurityScheme {
    #[serde(rename = "type")]
    pub scheme_type: String,
    pub scheme: String,
    #[serde(rename = "bearerFormat")]
    pub bearer_format: String,
}

pub fn generate_spec() -> OpenApiSpec {
    let mut paths = std::collections::BTreeMap::new();

    add_path(&mut paths, "/healthz", "GET", "Health check", "health");
    add_path(&mut paths, "/readyz", "GET", "Readiness probe", "health");
    add_path(&mut paths, "/auth/challenge", "POST", "Request auth challenge", "auth");
    add_path(&mut paths, "/auth/verify", "POST", "Verify signed challenge", "auth");
    add_path(&mut paths, "/auth/refresh", "POST", "Refresh JWT token", "auth");
    add_path(&mut paths, "/users/me", "GET", "Get current user profile", "users");
    add_path(&mut paths, "/users/me", "PUT", "Update user profile", "users");
    add_path(&mut paths, "/credit/score", "GET", "Get current credit score", "credit");
    add_path(&mut paths, "/credit/reports", "GET", "List credit reports", "credit");
    add_path(&mut paths, "/credit/ingest", "POST", "Trigger data ingestion", "credit");
    add_path(&mut paths, "/proofs/request", "POST", "Request proof generation", "proofs");
    add_path(&mut paths, "/proofs", "GET", "List proof requests", "proofs");
    add_path(&mut paths, "/pools", "GET", "List lending pools", "pools");
    add_path(&mut paths, "/pools/:id/deposit", "POST", "Deposit into pool", "pools");
    add_path(&mut paths, "/pools/:id/borrow", "POST", "Borrow from pool", "pools");
    add_path(&mut paths, "/disputes", "GET", "List disputes", "disputes");
    add_path(&mut paths, "/disputes", "POST", "File a dispute", "disputes");
    add_path(&mut paths, "/analytics/overview", "GET", "Platform overview", "analytics");
    add_path(&mut paths, "/metrics", "GET", "Prometheus metrics", "monitoring");

    let mut security_schemes = std::collections::BTreeMap::new();
    security_schemes.insert(
        "BearerAuth".to_string(),
        SecurityScheme {
            scheme_type: "http".to_string(),
            scheme: "bearer".to_string(),
            bearer_format: "JWT".to_string(),
        },
    );

    OpenApiSpec {
        openapi: "3.0.3".to_string(),
        info: ApiInfo {
            title: "ZK Credit Bureau API".to_string(),
            description: "Zero-Knowledge Credit Bureau & Undercollateralized DeFi Engine API"
                .to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            contact: ApiContact {
                name: "ZK Credit Bureau".to_string(),
                url: "https://github.com/zk-credit-bureau".to_string(),
            },
        },
        servers: vec![
            ApiServer {
                url: "http://localhost:8080".to_string(),
                description: "Local development".to_string(),
            },
        ],
        paths,
        components: Components { security_schemes },
    }
}

fn add_path(
    paths: &mut std::collections::BTreeMap<String, PathItem>,
    path: &str,
    method: &str,
    summary: &str,
    tag: &str,
) {
    let operation = Operation {
        summary: summary.to_string(),
        tags: vec![tag.to_string()],
        security: if tag != "health" && tag != "monitoring" {
            let mut map = std::collections::HashMap::new();
            map.insert("BearerAuth".to_string(), vec![]);
            Some(vec![map])
        } else {
            None
        },
        responses: {
            let mut r = std::collections::BTreeMap::new();
            r.insert(
                "200".to_string(),
                ApiResponse {
                    description: "Successful response".to_string(),
                },
            );
            r
        },
    };

    let item = paths.entry(path.to_string()).or_insert(PathItem {
        get: None,
        post: None,
        put: None,
        delete: None,
    });

    match method {
        "GET" => item.get = Some(operation),
        "POST" => item.post = Some(operation),
        "PUT" => item.put = Some(operation),
        "DELETE" => item.delete = Some(operation),
        _ => {}
    }
}
