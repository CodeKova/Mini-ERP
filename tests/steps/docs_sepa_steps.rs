use cucumber::{given, then, when};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use tempfile::TempDir;

use super::ErpWorld;

#[derive(Debug, Default)]
pub struct DocsSepaWorldState {
    pub mcp_doc: Option<String>,
    pub sepa_dir_exists: bool,
    pub temp_dir: Option<TempDir>,
    pub download_dir: Option<PathBuf>,
    pub pre_existing_zip: Option<PathBuf>,
    pub pre_existing_zip_bytes: Option<Vec<u8>>,
    pub dataset_url: Option<String>,
    pub last_exit_code: Option<i32>,
    pub last_stderr: String,
    pub last_stdout: String,
    pub server_stop: Option<Arc<AtomicBool>>,
    pub server_addr: Option<String>,
}

fn find_python_bin() -> String {
    for cand in ["python3", "python"] {
        if let Ok(out) = Command::new(cand)
            .args([
                "-c",
                "import sys; raise SystemExit(0 if sys.version_info >= (3, 9) else 1)",
            ])
            .output()
        {
            if out.status.success() {
                return cand.to_string();
            }
        }
    }
    panic!("Se requiere Python >= 3.9 en PATH para ejecutar escenarios SEPA");
}

fn generate_valid_zip_bytes(marker: &str) -> Vec<u8> {
    let py = find_python_bin();
    let script = r#"import io, sys, zipfile
marker = sys.argv[1]
buf = io.BytesIO()
with zipfile.ZipFile(buf, 'w', compression=zipfile.ZIP_DEFLATED) as zf:
    zf.writestr('comercio.csv', 'id_comercio|id_bandera|comercio_cuit|comercio_razon_social|comercio_bandera_nombre\n1|1|30-12345678-9|Comercio BDD|BDD\n')
    zf.writestr('productos.csv', f'id_comercio|id_bandera|id_sucursal|id_producto|productos_ean|productos_descripcion|productos_cantidad_presentacion|productos_unidad_medida_presentacion|productos_marca|productos_precio_lista\n1|1|1|7790001000019|1|{marker}|1|UN|PRUEBA|1000.00\n')
sys.stdout.buffer.write(buf.getvalue())
"#;
    let out = Command::new(py)
        .args(["-c", script, marker])
        .output()
        .expect("generar ZIP válido con Python");
    assert!(
        out.status.success(),
        "falló generación de ZIP de prueba: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

fn start_mock_sepa_server(zip_bytes: Option<Vec<u8>>) -> (String, Arc<AtomicBool>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind servidor SEPA simulado");
    let addr = listener.local_addr().expect("local_addr").to_string();
    listener
        .set_nonblocking(true)
        .expect("set_nonblocking servidor SEPA simulado");
    let stop = Arc::new(AtomicBool::new(false));
    let stop_clone = stop.clone();

    thread::spawn(move || {
        while !stop_clone.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first_line = req.lines().next().unwrap_or("");
                    let path = first_line.split_whitespace().nth(1).unwrap_or("/");

                    if let Some(ref zbytes) = zip_bytes {
                        if path.starts_with("/api/3/action/package_show") {
                            let body = r#"{"success":true,"result":{"resources":[{"format":"ZIP","url":"/files/sepa_latest.zip","last_modified":"2026-12-20T12:00:00"}]}}"#;
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                body.len(),
                                body
                            );
                            let _ = stream.write_all(resp.as_bytes());
                        } else if path == "/files/sepa_latest.zip" {
                            let header = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                zbytes.len()
                            );
                            let _ = stream.write_all(header.as_bytes());
                            let _ = stream.write_all(zbytes);
                        } else {
                            let _ = stream.write_all(
                                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            );
                        }
                    } else {
                        let body = b"Service Unavailable";
                        let header = format!(
                            "HTTP/1.1 503 Service Unavailable\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(header.as_bytes());
                        let _ = stream.write_all(body);
                    }
                    let _ = stream.flush();
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });

    (addr, stop)
}

#[when("se revisa la documentación operativa del servidor MCP")]
async fn when_se_revisa_doc_mcp(world: &mut ErpWorld) {
    let content = std::fs::read_to_string("docs/mcp.md").expect("leer docs/mcp.md");
    world.docs_sepa.mcp_doc = Some(content);
}

#[then("la guía describe las 5 herramientas MCP vigentes")]
async fn then_guia_describe_5_herramientas(world: &mut ErpWorld) {
    let doc = world
        .docs_sepa
        .mcp_doc
        .as_deref()
        .expect("docs/mcp.md debe estar cargado");
    for tool in [
        "ingesta_esquema",
        "catalogo_consultar",
        "ingesta_simular",
        "ingesta_confirmar",
        "ingesta_consultar_lote",
    ] {
        assert!(
            doc.contains(tool),
            "docs/mcp.md debe documentar la herramienta {tool}"
        );
    }
}

#[then("la guía detalla la autenticación ADMIN con flujo en dos pasos")]
async fn then_guia_detalla_admin_y_dos_pasos(world: &mut ErpWorld) {
    let doc = world
        .docs_sepa
        .mcp_doc
        .as_deref()
        .expect("docs/mcp.md debe estar cargado");
    for needle in [
        "ADMIN",
        "Authorization: Bearer",
        "ERP_MCP_CONFIRM_TTL_SECS",
        "POST /mcp",
        "405",
        "confirmation_token",
        "idempotency_key",
    ] {
        assert!(
            doc.contains(needle),
            "docs/mcp.md debe contener '{needle}'"
        );
    }
}

#[then("el ejemplo de configuración no incluye tokens ni secretos reales")]
async fn then_ejemplo_sin_secretos(world: &mut ErpWorld) {
    let doc = world
        .docs_sepa
        .mcp_doc
        .as_deref()
        .expect("docs/mcp.md debe estar cargado");
    assert!(
        doc.contains("Bearer ${ERP_API_TOKEN}"),
        "docs/mcp.md debe usar placeholder de entorno en .mcp.json"
    );
    assert!(
        !doc.contains("erp_tok_"),
        "docs/mcp.md no debe contener tokens reales"
    );
}

#[when("se inspecciona el directorio de scripts SEPA del repositorio")]
async fn when_se_inspecciona_scripts_sepa(world: &mut ErpWorld) {
    world.docs_sepa.sepa_dir_exists = Path::new("scripts/sepa").is_dir();
}

#[then("existen el motor Python sin dependencias externas")]
async fn then_existe_motor_python(world: &mut ErpWorld) {
    assert!(world.docs_sepa.sepa_dir_exists);
    let importer = Path::new("scripts/sepa/sepa_importer.py");
    assert!(importer.is_file(), "debe existir scripts/sepa/sepa_importer.py");
    let content = std::fs::read_to_string(importer).expect("leer sepa_importer.py");
    assert!(
        !content.contains("import requests"),
        "sepa_importer.py no debe depender de requests"
    );
    assert!(
        content.contains("zipfile.is_zipfile") && content.contains("os.replace"),
        "sepa_importer.py debe validar ZIP y reemplazar atómicamente"
    );
}

#[then("existen los wrappers multiplataforma junto con la plantilla sin token")]
async fn then_existen_wrappers_y_plantilla(_world: &mut ErpWorld) {
    assert!(Path::new("scripts/sepa/sepa-import.sh").is_file());
    assert!(Path::new("scripts/sepa/sepa-import.ps1").is_file());
    let cfg_example = std::fs::read_to_string("scripts/sepa/config.example.json")
        .expect("leer config.example.json");
    let parsed: serde_json::Value =
        serde_json::from_str(&cfg_example).expect("parsear config.example.json");
    assert_eq!(
        parsed.get("token").and_then(|v| v.as_str()),
        Some(""),
        "config.example.json debe tener token vacío"
    );
}

#[then("los datos locales, archivos ZIP y manifiesto MCP permanecen ignorados")]
async fn then_archivos_permanecen_ignorados(_world: &mut ErpWorld) {
    for target in [".sepa-import/config.json", "sepa_test.zip", ".mcp.json", ".env"] {
        let status = Command::new("git")
            .args(["check-ignore", "-q", target])
            .status()
            .expect("ejecutar git check-ignore");
        assert!(
            status.success(),
            "git debe seguir ignorando '{target}'"
        );
    }
}

#[given("una fuente remota SEPA simulada que publica un recurso ZIP válido")]
async fn given_fuente_sepa_valida(world: &mut ErpWorld) {
    let dir = TempDir::new().expect("crear TempDir SEPA");
    let dl_dir = dir.path().join("downloads");
    let zip_bytes = generate_valid_zip_bytes("bdd-ckan-ok");
    let (addr, stop) = start_mock_sepa_server(Some(zip_bytes));

    world.docs_sepa.dataset_url = Some(format!("http://{addr}/dataset/sepa-precios"));
    world.docs_sepa.download_dir = Some(dl_dir);
    world.docs_sepa.server_stop = Some(stop);
    world.docs_sepa.server_addr = Some(addr);
    world.docs_sepa.temp_dir = Some(dir);
}

#[given("una fuente remota SEPA simulada con respuesta HTTP 503")]
async fn given_fuente_sepa_503(world: &mut ErpWorld) {
    let dir = TempDir::new().expect("crear TempDir SEPA 503");
    let dl_dir = dir.path().join("downloads");
    std::fs::create_dir_all(&dl_dir).expect("crear download_dir");

    let valid_bytes = generate_valid_zip_bytes("previo-bdd");
    let existing = dl_dir.join("sepa_latest.zip");
    std::fs::write(&existing, &valid_bytes).expect("escribir ZIP previo válido");

    let (addr, stop) = start_mock_sepa_server(None);

    world.docs_sepa.dataset_url = Some(format!("http://{addr}/dataset/sepa-precios"));
    world.docs_sepa.download_dir = Some(dl_dir);
    world.docs_sepa.pre_existing_zip = Some(existing);
    world.docs_sepa.pre_existing_zip_bytes = Some(valid_bytes);
    world.docs_sepa.server_stop = Some(stop);
    world.docs_sepa.server_addr = Some(addr);
    world.docs_sepa.temp_dir = Some(dir);
}

#[when("el script SEPA ejecuta la autodescarga del último dataset")]
async fn when_script_sepa_autodescarga(world: &mut ErpWorld) {
    let dir = world.docs_sepa.temp_dir.as_ref().expect("temp_dir SEPA");
    let dl_dir = world.docs_sepa.download_dir.as_ref().expect("download_dir");
    let dataset_url = world.docs_sepa.dataset_url.as_ref().expect("dataset_url");
    let cfg_path = dir.path().join("config.json");
    let cache_dir = dir.path().join("cache");
    std::fs::write(
        &cfg_path,
        r#"{"url":"http://127.0.0.1:3000","token":""}"#,
    )
    .expect("escribir config temporal");

    let py = find_python_bin();
    let out = Command::new(py)
        .args([
            "scripts/sepa/sepa_importer.py",
            "--config",
            cfg_path.to_str().unwrap(),
            "--auto-download",
            "--download-dir",
            dl_dir.to_str().unwrap(),
            "--dataset-url",
            dataset_url,
            "--cache-dir",
            cache_dir.to_str().unwrap(),
            "--download-timeout",
            "5",
            "--cache-only",
        ])
        .output()
        .expect("ejecutar sepa_importer.py");

    world.docs_sepa.last_exit_code = out.status.code();
    world.docs_sepa.last_stdout = String::from_utf8_lossy(&out.stdout).to_string();
    world.docs_sepa.last_stderr = String::from_utf8_lossy(&out.stderr).to_string();

    if let Some(stop) = world.docs_sepa.server_stop.take() {
        stop.store(true, Ordering::Relaxed);
    }
}

#[then("guarda el archivo ZIP validado sin dejar temporales residuales")]
async fn then_guarda_zip_sin_temporales(world: &mut ErpWorld) {
    assert_eq!(
        world.docs_sepa.last_exit_code,
        Some(0),
        "autodescarga debe terminar en 0; stderr={}",
        world.docs_sepa.last_stderr
    );
    let dl_dir = world.docs_sepa.download_dir.as_ref().expect("download_dir");
    let zip_path = dl_dir.join("sepa_latest.zip");
    assert!(zip_path.is_file(), "debe existir sepa_latest.zip");
    assert!(
        std::fs::metadata(&zip_path).expect("metadata zip").len() > 0,
        "el ZIP descargado debe tener tamaño > 0"
    );
    for entry in std::fs::read_dir(dl_dir).expect("leer download_dir") {
        let name = entry.expect("entry").file_name().to_string_lossy().to_string();
        assert!(
            !name.ends_with(".part"),
            "no deben quedar archivos .part residuales: {name}"
        );
    }
}

#[then("finaliza con error explícito indicando usar un archivo local")]
async fn then_finaliza_error_explicito(world: &mut ErpWorld) {
    let code = world.docs_sepa.last_exit_code.unwrap_or(0);
    assert_ne!(code, 0, "debe fallar con código != 0 ante HTTP 503");
    assert!(
        world.docs_sepa.last_stderr.contains("--zip"),
        "stderr debe indicar usar --zip <ruta-local>; obtenido: {}",
        world.docs_sepa.last_stderr
    );
}

#[then("no sobrescribe ningún archivo ZIP previo válido")]
async fn then_no_sobrescribe_zip_previo(world: &mut ErpWorld) {
    let existing = world
        .docs_sepa
        .pre_existing_zip
        .as_ref()
        .expect("pre_existing_zip");
    let expected = world
        .docs_sepa
        .pre_existing_zip_bytes
        .as_ref()
        .expect("pre_existing_zip_bytes");
    let actual = std::fs::read(existing).expect("leer ZIP previo");
    assert_eq!(&actual, expected, "el ZIP previo válido no debe alterarse");
}
