use minijinja::{context, Environment};
use std::sync::Arc;

use crate::domain::money::{
    formatear_bp_ar, formatear_centavos_ars, formatear_mili_ar, BasisPoints, Centavos, MiliUnidades,
};

#[derive(Clone)]
pub struct TemplateEngine {
    env: Arc<Environment<'static>>,
}

pub struct AdminSistemaView<'a> {
    pub estado: &'a crate::db::sistema_repo::SistemaEstado,
    pub variables_erp: &'a [super::sistema_routes::ConfigVarRow],
    pub sesiones: &'a [crate::db::sistema_repo::SesionSistemaRow],
    pub auditoria: &'a [crate::db::sistema_repo::AdminAuditoriaRow],
    pub usuarios_caja: &'a [crate::db::sistema_repo::UsuarioCajaRow],
    pub tiene_pin_supervisor: bool,
}

fn agrupar_miles_u64(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn es_fraccion_verdadero(val: Option<&minijinja::Value>) -> bool {
    match val {
        Some(v) => v.is_true() || v.as_i64() == Some(1),
        None => false,
    }
}

pub fn formatear_centavos_input(centavos: i64) -> String {
    let sign = if centavos < 0 { "-" } else { "" };
    let abs = centavos.unsigned_abs();
    let ent = abs / 100;
    let dec = abs % 100;
    format!("{sign}{ent},{dec:02}")
}

pub fn formatear_cantidad_input(mili: i64, permite_fraccion: bool) -> String {
    if permite_fraccion {
        mili.to_string()
    } else if mili % 1000 == 0 {
        (mili / 1000).to_string()
    } else {
        let sign = if mili < 0 { "-" } else { "" };
        let abs = mili.unsigned_abs();
        format!("{sign}{},{:03}", abs / 1000, abs % 1000)
    }
}

pub fn formatear_cantidad_humana(mili: i64, permite_fraccion: bool) -> String {
    if permite_fraccion {
        let signo = if mili < 0 { "-" } else { "" };
        let abs = mili.unsigned_abs();
        format!("{signo}{} g", agrupar_miles_u64(abs))
    } else {
        let unidades = mili / 1000;
        let signo = if unidades < 0 { "-" } else { "" };
        let abs = unidades.unsigned_abs();
        format!("{signo}{} UN", agrupar_miles_u64(abs))
    }
}

impl TemplateEngine {
    pub fn new() -> Result<Self, minijinja::Error> {
        let mut env = Environment::new();
        env.add_filter("ars", |v: i64| formatear_centavos_ars(Centavos(v)));
        env.add_filter("ars_input", |v: i64| formatear_centavos_input(v));
        env.add_filter("pct_bp", |v: i64| formatear_bp_ar(BasisPoints(v)));
        env.add_filter("mili", |v: i64| formatear_mili_ar(MiliUnidades(v)));
        env.add_filter(
            "cantidad_humana",
            |v: i64, permite_fraccion: Option<minijinja::Value>| {
                formatear_cantidad_humana(v, es_fraccion_verdadero(permite_fraccion.as_ref()))
            },
        );
        env.add_filter(
            "cantidad_input",
            |v: i64, permite_fraccion: Option<minijinja::Value>| {
                formatear_cantidad_input(v, es_fraccion_verdadero(permite_fraccion.as_ref()))
            },
        );
        env.add_filter("unidad_humana", |permite_fraccion: minijinja::Value| {
            if es_fraccion_verdadero(Some(&permite_fraccion)) {
                "g"
            } else {
                "UN"
            }
        });
        env.add_template("base.html", include_str!("../../templates/base.html"))?;
        env.add_template(
            "layouts/admin.html",
            include_str!("../../templates/layouts/admin.html"),
        )?;
        env.add_template(
            "layouts/caja.html",
            include_str!("../../templates/layouts/caja.html"),
        )?;
        env.add_template(
            "partials/topbar_turno.html",
            include_str!("../../templates/partials/topbar_turno.html"),
        )?;
        env.add_template(
            "partials/shell.html",
            include_str!("../../templates/partials/shell.html"),
        )?;
        env.add_template(
            "components/macros.html",
            include_str!("../../templates/components/macros.html"),
        )?;
        env.add_template("login.html", include_str!("../../templates/login.html"))?;
        env.add_template(
            "caja/panel.html",
            include_str!("../../templates/caja/panel.html"),
        )?;
        env.add_template(
            "caja/arqueo.html",
            include_str!("../../templates/caja/arqueo.html"),
        )?;
        env.add_template(
            "caja/arqueo_ciego.html",
            include_str!("../../templates/caja/arqueo_ciego.html"),
        )?;
        env.add_template(
            "caja/clientes.html",
            include_str!("../../templates/caja/clientes.html"),
        )?;
        env.add_template(
            "caja/cuentas_corrientes.html",
            include_str!("../../templates/caja/cuentas_corrientes.html"),
        )?;
        env.add_template(
            "caja/devoluciones.html",
            include_str!("../../templates/caja/devoluciones.html"),
        )?;
        env.add_template(
            "caja/_devoluciones_tickets.html",
            include_str!("../../templates/caja/_devoluciones_tickets.html"),
        )?;
        env.add_template(
            "pos/panel.html",
            include_str!("../../templates/pos/panel.html"),
        )?;
        env.add_template(
            "pos/buscar_resultados.html",
            include_str!("../../templates/pos/buscar_resultados.html"),
        )?;
        env.add_template(
            "admin/codigos.html",
            include_str!("../../templates/admin/codigos.html"),
        )?;
        env.add_template(
            "admin/_codigos_tabla.html",
            include_str!("../../templates/admin/_codigos_tabla.html"),
        )?;
        env.add_template(
            "admin/_codigos_row.html",
            include_str!("../../templates/admin/_codigos_row.html"),
        )?;
        env.add_template(
            "admin/compras.html",
            include_str!("../../templates/admin/compras.html"),
        )?;
        env.add_template(
            "admin/proveedores.html",
            include_str!("../../templates/admin/proveedores.html"),
        )?;
        env.add_template(
            "admin/_proveedor_productos_fragment.html",
            include_str!("../../templates/admin/_proveedor_productos_fragment.html"),
        )?;
        env.add_template(
            "admin/comparador_fragment.html",
            include_str!("../../templates/admin/comparador_fragment.html"),
        )?;
        env.add_template(
            "admin/categorias.html",
            include_str!("../../templates/admin/categorias.html"),
        )?;
        env.add_template(
            "admin/remarcador.html",
            include_str!("../../templates/admin/remarcador.html"),
        )?;
        env.add_template(
            "admin/remarcador_preview.html",
            include_str!("../../templates/admin/remarcador_preview.html"),
        )?;
        env.add_template(
            "admin/csv.html",
            include_str!("../../templates/admin/csv.html"),
        )?;
        env.add_template(
            "admin/dashboard.html",
            include_str!("../../templates/admin/dashboard.html"),
        )?;
        env.add_template(
            "admin/dashboard_kpis.html",
            include_str!("../../templates/admin/dashboard_kpis.html"),
        )?;
        env.add_template(
            "admin/alertas.html",
            include_str!("../../templates/admin/alertas.html"),
        )?;
        env.add_template(
            "admin/_alertas_contenido.html",
            include_str!("../../templates/admin/_alertas_contenido.html"),
        )?;
        env.add_template(
            "admin/inventario.html",
            include_str!("../../templates/admin/inventario.html"),
        )?;
        env.add_template(
            "admin/_inventario_tabla.html",
            include_str!("../../templates/admin/_inventario_tabla.html"),
        )?;
        env.add_template(
            "admin/backups.html",
            include_str!("../../templates/admin/backups.html"),
        )?;
        env.add_template(
            "admin/tokens.html",
            include_str!("../../templates/admin/tokens.html"),
        )?;
        env.add_template(
            "admin/sistema.html",
            include_str!("../../templates/admin/sistema.html"),
        )?;
        env.add_template(
            "admin/medios_pago_row.html",
            include_str!("../../templates/admin/medios_pago_row.html"),
        )?;
        env.add_template(
            "admin/medios_pago.html",
            include_str!("../../templates/admin/medios_pago.html"),
        )?;
        env.add_template(
            "admin/_pedidos_papelera_tabla.html",
            include_str!("../../templates/admin/_pedidos_papelera_tabla.html"),
        )?;
        env.add_template(
            "admin/pedidos_papelera.html",
            include_str!("../../templates/admin/pedidos_papelera.html"),
        )?;
        Ok(Self { env: Arc::new(env) })
    }

    pub fn render_login(&self) -> Result<String, minijinja::Error> {
        self.env.get_template("login.html")?.render(context!())
    }

    pub fn render_caja_panel(
        &self,
        username: &str,
        rol: &str,
        turno: Option<&crate::domain::caja::TurnoCajaResumen>,
        hid_max_interval_ms: u64,
    ) -> Result<String, minijinja::Error> {
        self.env.get_template("caja/panel.html")?.render(context!(
            username => username,
            rol => rol,
            active_nav => "caja",
            turno => turno,
            hid_max_interval_ms => hid_max_interval_ms
        ))
    }

    pub fn render_pos_panel(
        &self,
        username: &str,
        rol: &str,
        turno: Option<&crate::domain::caja::TurnoCajaResumen>,
        hid_max_interval_ms: u64,
        medios_pago: &[crate::domain::medios_pago::MedioPagoConfig],
        clientes: &[crate::domain::cc::ClienteResumen],
    ) -> Result<String, minijinja::Error> {
        self.env.get_template("pos/panel.html")?.render(context!(
            username => username,
            rol => rol,
            active_nav => "pos",
            turno => turno,
            hid_max_interval_ms => hid_max_interval_ms,
            medios_pago => medios_pago,
            clientes => clientes
        ))
    }

    pub fn render_pos_buscar_resultados(
        &self,
        items: &[crate::domain::catalogo::ProductoBusquedaItem],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("pos/buscar_resultados.html")?
            .render(context!(items => items))
    }

    pub fn render_admin_codigos(
        &self,
        username: &str,
        rol: &str,
        productos: &[crate::domain::catalogo::ProductoConCodigos],
        filtro: &str,
        rubros: &[crate::domain::catalogo::CategoriaItem],
        marcas: &[crate::domain::catalogo::CategoriaItem],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/codigos.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "codigos",
                productos => productos,
                filtro => filtro,
                rubros => rubros,
                marcas => marcas
            ))
    }

    pub fn render_admin_codigos_tabla(
        &self,
        productos: &[crate::domain::catalogo::ProductoConCodigos],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/_codigos_tabla.html")?
            .render(context!(productos => productos))
    }

    pub fn render_admin_codigos_row(
        &self,
        producto: &crate::domain::catalogo::ProductoConCodigos,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/_codigos_row.html")?
            .render(context!(p => producto))
    }

    pub fn render_arqueo_admin(
        &self,
        username: &str,
        rol: &str,
        arqueo: &crate::domain::caja::DetalleArqueoAdmin,
    ) -> Result<String, minijinja::Error> {
        self.env.get_template("caja/arqueo.html")?.render(context!(
            username => username,
            rol => rol,
            active_nav => "caja",
            arqueo => arqueo
        ))
    }

    pub fn render_caja_arqueo_ciego(
        &self,
        username: &str,
        rol: &str,
        arqueo: &crate::domain::caja::ArqueoCiegoOperador,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("caja/arqueo_ciego.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "arqueo",
                turno => arqueo.turno.as_ref(),
                arqueo => arqueo
            ))
    }

    pub fn render_admin_compras(
        &self,
        username: &str,
        rol: &str,
        proveedores: &[crate::domain::compras::ProveedorResumen],
        facturas: &[crate::domain::compras::FacturaCompraResumen],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/compras.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "compras",
                proveedores => proveedores,
                facturas => facturas
            ))
    }

    pub fn render_admin_proveedores(
        &self,
        username: &str,
        rol: &str,
        proveedores: &[crate::domain::compras::ProveedorResumen],
        filtro_q: Option<&str>,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/proveedores.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "proveedores",
                proveedores => proveedores,
                filtro_q => filtro_q
            ))
    }

    pub fn render_admin_proveedor_productos_fragment(
        &self,
        proveedor_id: i64,
        items: &[crate::domain::compras::ProveedorProductoItem],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/_proveedor_productos_fragment.html")?
            .render(context!(
                proveedor_id => proveedor_id,
                items => items
            ))
    }

    pub fn render_admin_comparador_fragment(
        &self,
        producto_id: i64,
        items: &[crate::domain::compras::ComparativaProveedorItem],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/comparador_fragment.html")?
            .render(context!(producto_id => producto_id, items => items))
    }

    pub fn render_caja_clientes(
        &self,
        username: &str,
        rol: &str,
        clientes: &[crate::domain::cc::ClienteResumen],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("caja/clientes.html")?
            .render(context!(username => username, rol => rol, active_nav => "clientes", clientes => clientes))
    }

    pub fn render_caja_cuentas_corrientes(
        &self,
        username: &str,
        rol: &str,
        clientes: &[crate::domain::cc::ClienteResumen],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("caja/cuentas_corrientes.html")?
            .render(context!(username => username, rol => rol, active_nav => "cuentas_corrientes", clientes => clientes))
    }

    pub fn render_caja_devoluciones(
        &self,
        username: &str,
        rol: &str,
        turno: Option<&crate::domain::caja::TurnoCajaResumen>,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("caja/devoluciones.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "devoluciones",
                turno => turno
            ))
    }

    pub fn render_caja_devoluciones_tickets(
        &self,
        tickets: &[crate::domain::devoluciones::TicketDevolucionResumen],
        query: &str,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("caja/_devoluciones_tickets.html")?
            .render(context!(tickets => tickets, query => query))
    }

    pub fn render_admin_categorias(
        &self,
        username: &str,
        rol: &str,
        categorias: &[crate::domain::catalogo::CategoriaItem],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/categorias.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "categorias",
                categorias => categorias
            ))
    }

    pub fn render_admin_remarcador(
        &self,
        username: &str,
        rol: &str,
        rubros: &[crate::domain::catalogo::CategoriaItem],
        marcas: &[crate::domain::catalogo::CategoriaItem],
        proveedores: &[crate::domain::compras::ProveedorResumen],
        historial: &[crate::domain::remarcador::RemarcacionHistorialItem],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/remarcador.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "remarcador",
                rubros => rubros,
                marcas => marcas,
                proveedores => proveedores,
                historial => historial
            ))
    }

    pub fn render_admin_remarcador_preview(
        &self,
        preview: &crate::domain::remarcador::RemarcacionPreview,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/remarcador_preview.html")?
            .render(context!(preview => preview))
    }

    pub fn render_admin_csv(&self, username: &str, rol: &str) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/csv.html")?
            .render(context!(username => username, rol => rol, active_nav => "csv"))
    }

    pub fn render_topbar_turno(
        &self,
        turno: Option<&crate::domain::caja::TurnoCajaResumen>,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("partials/topbar_turno.html")?
            .render(context!(turno => turno))
    }

    pub fn render_admin_dashboard(
        &self,
        username: &str,
        rol: &str,
        resumen: &crate::domain::dashboard::DashboardResumen,
    ) -> Result<String, minijinja::Error> {
        self.render_admin_dashboard_con_turno(username, rol, resumen, None)
    }

    pub fn render_admin_dashboard_con_turno(
        &self,
        username: &str,
        rol: &str,
        resumen: &crate::domain::dashboard::DashboardResumen,
        turno: Option<&crate::domain::caja::TurnoCajaResumen>,
    ) -> Result<String, minijinja::Error> {
        let extra = crate::domain::dashboard::DashboardPanelExtra::default();
        self.render_admin_dashboard_panel(username, rol, resumen, &extra, turno)
    }

    pub fn render_admin_dashboard_panel(
        &self,
        username: &str,
        rol: &str,
        resumen: &crate::domain::dashboard::DashboardResumen,
        extra: &crate::domain::dashboard::DashboardPanelExtra,
        turno: Option<&crate::domain::caja::TurnoCajaResumen>,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/dashboard.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "dashboard",
                resumen => resumen,
                extra => extra,
                turno => turno
            ))
    }

    pub fn render_admin_dashboard_kpis(
        &self,
        resumen: &crate::domain::dashboard::DashboardResumen,
    ) -> Result<String, minijinja::Error> {
        let extra = crate::domain::dashboard::DashboardPanelExtra::default();
        self.render_admin_dashboard_kpis_panel(resumen, &extra)
    }

    pub fn render_admin_dashboard_kpis_panel(
        &self,
        resumen: &crate::domain::dashboard::DashboardResumen,
        extra: &crate::domain::dashboard::DashboardPanelExtra,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/dashboard_kpis.html")?
            .render(context!(resumen => resumen, extra => extra))
    }

    pub fn render_admin_alertas(
        &self,
        username: &str,
        rol: &str,
        alertas: &crate::domain::dashboard::AlertasResumen,
    ) -> Result<String, minijinja::Error> {
        self.render_admin_alertas_con_turno(username, rol, alertas, "todas", None)
    }

    pub fn render_admin_alertas_con_turno(
        &self,
        username: &str,
        rol: &str,
        alertas: &crate::domain::dashboard::AlertasResumen,
        tipo_filtro: &str,
        turno: Option<&crate::domain::caja::TurnoCajaResumen>,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/alertas.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "alertas",
                alertas => alertas,
                tipo_filtro => tipo_filtro,
                turno => turno
            ))
    }

    pub fn render_admin_alertas_contenido(
        &self,
        alertas: &crate::domain::dashboard::AlertasResumen,
        tipo_filtro: &str,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/_alertas_contenido.html")?
            .render(context!(
                alertas => alertas,
                tipo_filtro => tipo_filtro
            ))
    }

    pub fn render_admin_inventario(
        &self,
        username: &str,
        rol: &str,
        vista: &crate::domain::inventario::InventarioVista,
        turno: Option<&crate::domain::caja::TurnoCajaResumen>,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/inventario.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "inventario",
                vista => vista,
                turno => turno
            ))
    }

    pub fn render_admin_inventario_tabla(
        &self,
        vista: &crate::domain::inventario::InventarioVista,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/_inventario_tabla.html")?
            .render(context!(vista => vista))
    }

    pub fn render_admin_backups(
        &self,
        username: &str,
        rol: &str,
        historial: &[crate::domain::backups::BackupRegistro],
        backup_dir: &str,
        external_dir: Option<&str>,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/backups.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "backups",
                historial => historial,
                backup_dir => backup_dir,
                external_dir => external_dir
            ))
    }

    pub fn render_admin_tokens(
        &self,
        username: &str,
        rol: &str,
        tokens: &[serde_json::Value],
        nuevo_token: Option<&str>,
        error_msg: Option<&str>,
    ) -> Result<String, minijinja::Error> {
        let tmpl = self.env.get_template("admin/tokens.html")?;
        tmpl.render(context!(
            username => username,
            rol => rol,
            active_nav => "tokens",
            tokens => tokens,
            nuevo_token => nuevo_token,
            error_msg => error_msg
        ))
    }

    pub fn render_admin_sistema(
        &self,
        username: &str,
        rol: &str,
        view: &AdminSistemaView<'_>,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/sistema.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "sistema",
                estado => view.estado,
                variables_erp => view.variables_erp,
                sesiones => view.sesiones,
                auditoria => view.auditoria,
                usuarios_caja => view.usuarios_caja,
                tiene_pin_supervisor => view.tiene_pin_supervisor
            ))
    }

    pub fn render_admin_medios_pago(
        &self,
        username: &str,
        rol: &str,
        medios: &[super::medios_pago_routes::MedioPagoView],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/medios_pago.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "medios_pago",
                medios => medios
            ))
    }

    pub fn render_admin_medios_pago_row(
        &self,
        m: &super::medios_pago_routes::MedioPagoView,
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/medios_pago_row.html")?
            .render(context!(m => m))
    }

    pub fn render_admin_pedidos_papelera(
        &self,
        username: &str,
        rol: &str,
        estado_filtro: &str,
        filtro_q: &str,
        registros: &[crate::domain::pedidos::PedidoPapeleraRegistro],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/pedidos_papelera.html")?
            .render(context!(
                username => username,
                rol => rol,
                active_nav => "pedidos_papelera",
                estado_filtro => estado_filtro,
                filtro_q => filtro_q,
                registros => registros
            ))
    }

    pub fn render_admin_pedidos_papelera_tabla(
        &self,
        registros: &[crate::domain::pedidos::PedidoPapeleraRegistro],
    ) -> Result<String, minijinja::Error> {
        self.env
            .get_template("admin/_pedidos_papelera_tabla.html")?
            .render(context!(registros => registros))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dashboard::{AlertaBackupEstado, AlertasResumen, DashboardResumen};

    #[test]
    fn app_shell_filtra_navegacion_por_rol_y_expone_logout() {
        let engine = TemplateEngine::new().unwrap();

        let pos_html = engine
            .render_pos_panel("vend1", "VENDEDOR", None, 50, &[], &[])
            .unwrap();
        assert!(pos_html.contains("app-shell"));
        assert!(pos_html.contains("/pos/panel"));
        assert!(pos_html.contains("Cerrar sesión"));
        assert!(!pos_html.contains("/admin/panel"));
        assert!(!pos_html.contains("/admin/backups"));

        let resumen = DashboardResumen {
            periodo: "hoy".to_string(),
            periodo_etiqueta: "Hoy".to_string(),
            desde_ts: 0,
            hasta_ts: 1,
            ventas_devengadas_centavos: 1000,
            dinero_real_centavos: 1000,
            transferencias_pendientes_centavos: 0,
            transferencias_pendientes_cantidad: 0,
            margen_bruto_centavos: 500,
            deuda_cc_centavos: 0,
            deuda_proveedores_centavos: 0,
        };
        let dash_html = engine
            .render_admin_dashboard("admin1", "ADMIN", &resumen)
            .unwrap();
        assert!(dash_html.contains("app-shell"));
        assert!(
            dash_html.contains(r#"href="/admin/panel" class="shell-nav-link" aria-current="page""#)
        );
        assert!(dash_html.contains("Alertas"));
        assert!(dash_html.contains("Backups 3-2-1"));
        assert!(dash_html.contains("Cerrar sesión"));
        assert!(!dash_html.contains("fonts.googleapis.com"));
        assert!(!dash_html.contains("unpkg.com"));

        let alertas = AlertasResumen {
            ultimo_backup: AlertaBackupEstado {
                estado: "OK".to_string(),
                severidad: "ok".to_string(),
                mensaje: "OK".to_string(),
                creado_ts: None,
                detalle_error: None,
            },
            stock_negativo: vec![],
            stock_bajo: vec![],
            sin_rotacion: vec![],
            transferencias_pendientes: vec![],
            desvio_margen: vec![],
            latencia_us: 100,
            latencia_ms: 0,
        };
        let alertas_html = engine
            .render_admin_alertas("admin1", "ADMIN", &alertas)
            .unwrap();
        assert!(alertas_html
            .contains(r#"href="/admin/alertas" class="shell-nav-link" aria-current="page""#));
    }

    #[test]
    fn filtros_monetarios_argentinos_formatean_enteros() {
        let engine = TemplateEngine::new().unwrap();
        assert_eq!(
            engine
                .env
                .render_str("{{ v | ars }}", context!(v => 125_050_i64))
                .unwrap(),
            "$ 1.250,50"
        );
        assert_eq!(
            engine
                .env
                .render_str("{{ v | pct_bp }}", context!(v => 1050_i64))
                .unwrap(),
            "10,50 %"
        );
        assert_eq!(
            engine
                .env
                .render_str("{{ v | mili }}", context!(v => 1500_i64))
                .unwrap(),
            "1,500"
        );
    }
}
