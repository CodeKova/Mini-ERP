const test = require("node:test");
const assert = require("node:assert/strict");

const {
  createHidStateMachine,
  createCartState,
  resolveMaxIntervalMs,
  resolveBalanzaModo,
  validarDigitoVerificadorEan13,
  parseEan13Balanza,
  calcularCantidadMiliBalanza,
  parsePesosToCentavos,
  parsePorcentajeToBp,
  calcularTotalesCarrito,
  calcularVueltoCentavos,
  buildNuevoClientePayload,
  formatClienteOptionLabel,
  serializarItemsPedidoPayload,
  hidratarItemsDesdePedido,
  pedidoItemsCambiaron,
  formatDocInternoVentaHtml,
} = require("../../static/busqueda-hid.js");

test("ráfaga <= 65 ms de >= 4 caracteres + Enter emite SCAN_COMPLETE", () => {
  const sm = createHidStateMachine({ maxIntervalMs: 65, minLength: 4 });
  const chars = ["7", "7", "9", "1", "2", "3"];
  let t = 1000;
  for (const ch of chars) {
    const res = sm.handleKey({ key: ch, isEditable: false }, t);
    assert.equal(res.action, "BUFFER");
    t += 18;
  }
  const enterRes = sm.handleKey({ key: "Enter", isEditable: false }, t);
  assert.equal(enterRes.action, "SCAN_COMPLETE");
  assert.equal(enterRes.code, "779123");
  assert.equal(enterRes.preventDefault, true);
});

test("tipeo humano lento (> 65 ms) no dispara SCAN_COMPLETE", () => {
  const sm = createHidStateMachine({ maxIntervalMs: 65, minLength: 4 });
  let t = 1000;
  for (const ch of ["A", "B", "C", "D"]) {
    sm.handleKey({ key: ch, isEditable: true }, t);
    t += 110;
  }
  const enterRes = sm.handleKey({ key: "Enter", isEditable: true }, t);
  assert.equal(enterRes.action, "NONE");
  assert.equal(enterRes.preventDefault, false);
});

test("ráfaga corta (< 4 chars) + Enter no dispara SCAN_COMPLETE", () => {
  const sm = createHidStateMachine({ maxIntervalMs: 65, minLength: 4 });
  let t = 2000;
  for (const ch of ["A", "4", "1"]) {
    sm.handleKey({ key: ch, isEditable: false }, t);
    t += 15;
  }
  const enterRes = sm.handleKey({ key: "Enter", isEditable: false }, t);
  assert.equal(enterRes.action, "NONE");
});

test("override localStorage ajusta el umbral HID", () => {
  const fakeStorage = {
    getItem: (k) => (k === "erp_hid_max_interval_ms" ? "120" : null),
  };
  assert.equal(resolveMaxIntervalMs(65, fakeStorage), 120);
  assert.equal(resolveMaxIntervalMs(65, null), 65);

  const sm = createHidStateMachine({
    maxIntervalMs: resolveMaxIntervalMs(65, fakeStorage),
    minLength: 4,
  });
  let t = 500;
  for (const ch of ["C", "A", "N", "2", "0"]) {
    sm.handleKey({ key: ch, isEditable: false }, t);
    t += 90;
  }
  const enterRes = sm.handleKey({ key: "Enter", isEditable: false }, t);
  assert.equal(enterRes.action, "SCAN_COMPLETE");
  assert.equal(enterRes.code, "CAN20");
});

test("protege inputs editables durante tipeo normal", () => {
  const sm = createHidStateMachine({ maxIntervalMs: 65, minLength: 4 });
  const r1 = sm.handleKey({ key: "1", isEditable: true }, 100);
  const r2 = sm.handleKey({ key: "5", isEditable: true }, 120);
  assert.equal(r1.preventDefault, false);
  assert.equal(r2.preventDefault, false);
});

test("atajos fijos F2, F4, F9 y Escape retornan acciones con preventDefault", () => {
  const sm = createHidStateMachine();
  assert.deepEqual(sm.handleKey({ key: "F2" }, 10), {
    action: "FOCUS_SEARCH",
    preventDefault: true,
  });
  assert.deepEqual(sm.handleKey({ key: "F4" }, 20), {
    action: "FOCUS_QTY",
    preventDefault: true,
  });
  assert.deepEqual(sm.handleKey({ key: "F9" }, 30), {
    action: "SUBMIT_PRIMARY",
    preventDefault: true,
  });
  assert.deepEqual(sm.handleKey({ key: "Escape" }, 40), {
    action: "ESCAPE",
    preventDefault: true,
  });
});

test("carrito suma +1000 Mili-unidad en no fraccionados y pide foco en fraccionados", () => {
  const cart = createCartState();
  const fijo = {
    id: 1,
    nombre: "Martillo",
    precio_venta_centavos: 5000,
    permite_fraccion: false,
  };
  const frac = {
    id: 2,
    nombre: "Cable 2.5mm",
    precio_venta_centavos: 1400,
    permite_fraccion: true,
  };

  const r1 = cart.addOrIncrement(fijo);
  assert.equal(r1.focusQty, false);
  assert.equal(r1.item.cantidad_mili, 1000);

  const r2 = cart.addOrIncrement(fijo);
  assert.equal(r2.focusQty, false);
  assert.equal(r2.item.cantidad_mili, 2000);

  const r3 = cart.addOrIncrement(frac);
  assert.equal(r3.focusQty, true);
  assert.equal(r3.item.cantidad_mili, 1000);
});

test("carrito bloquea producto con precio_venta_centavos <= 0", () => {
  const cart = createCartState();
  const r0 = cart.addOrIncrement({
    id: 10,
    nombre: "Sin Precio",
    precio_venta_centavos: 0,
    permite_fraccion: false,
  });
  assert.equal(r0.rejectedZeroPrice, true);
  assert.equal(cart.getItems().length, 0);
});

test("carrito editable: incrementBy, removeItem, serialize e hydrate", () => {
  const cart = createCartState();
  cart.addOrIncrement({
    id: 1,
    nombre: "Martillo",
    precio_venta_centavos: 10000,
    permite_fraccion: false,
  });
  cart.addOrIncrement({
    id: 2,
    nombre: "Cable",
    precio_venta_centavos: 2000,
    permite_fraccion: true,
  });

  assert.equal(cart.incrementBy(1, 1000), true);
  assert.equal(cart.incrementBy(1, -5000), true);
  assert.equal(cart.getItems()[0].cantidad_mili, 1000);

  assert.equal(cart.incrementBy(2, 250), true);
  assert.equal(cart.getItems()[1].cantidad_mili, 1250);

  cart.setDiscountBp(500);
  const raw = cart.serialize();
  const cart2 = createCartState();
  assert.equal(cart2.hydrate(raw), true);
  assert.equal(cart2.getItems().length, 2);
  assert.equal(cart2.getDiscountBp(), 500);

  assert.equal(cart2.removeItem(1), true);
  assert.equal(cart2.getItems().length, 1);
});

test("cálculo entero de pesos, porcentajes, recargos y vuelto sin parseFloat", () => {
  assert.equal(parsePesosToCentavos("20000,50"), 2000050);
  assert.equal(parsePesosToCentavos("1.500,25"), 150025);
  assert.equal(parsePorcentajeToBp("10"), 1000);
  assert.equal(parsePorcentajeToBp("5,5"), 550);

  const items = [
    {
      producto_id: 1,
      nombre: "Taladro",
      precio_venta_centavos: 10000,
      permite_fraccion: false,
      cantidad_mili: 2000,
      descuento_bp: 0,
    },
  ];
  const totales = calcularTotalesCarrito(items, 1000, {
    recargo_bp: 1500,
    costo_fijo_centavos: 500,
  });
  assert.equal(totales.subtotal_bruto_centavos, 20000);
  assert.equal(totales.descuento_centavos, 2000);
  assert.equal(totales.subtotal_neto_centavos, 18000);
  assert.equal(totales.recargo_centavos, 3200);
  assert.equal(totales.total_a_cobrar_centavos, 21200);
  assert.equal(calcularVueltoCentavos(25000, totales.total_a_cobrar_centavos), 3800);
});

test("EAN-13 balanza: valida dígito verificador, parsea gramos/importe y calcula Mili-unidad sin parseFloat", () => {
  assert.equal(validarDigitoVerificadorEan13("2000420003504"), true);
  assert.equal(validarDigitoVerificadorEan13("2101050020005"), true);
  assert.equal(validarDigitoVerificadorEan13("2000420003509"), false);
  assert.equal(validarDigitoVerificadorEan13("12345"), false);

  assert.equal(parseEan13Balanza("7791234567890"), null);
  assert.equal(parseEan13Balanza("0042"), null);

  const badChk = parseEan13Balanza("2000420003509");
  assert.equal(badChk.valid, false);

  const zeroVal = parseEan13Balanza("2000420000008");
  assert.equal(zeroVal.valid, false);

  const gramos = parseEan13Balanza("2000420003504");
  assert.equal(gramos.valid, true);
  assert.equal(gramos.plu, "0042");
  assert.equal(gramos.modo, "gramos");
  assert.equal(calcularCantidadMiliBalanza(gramos, 400000), 350);

  const importe = parseEan13Balanza("2101050020005");
  assert.equal(importe.valid, true);
  assert.equal(importe.plu, "0105");
  assert.equal(importe.modo, "importe");
  assert.equal(calcularCantidadMiliBalanza(importe, 80000), 25);
  assert.equal(calcularCantidadMiliBalanza(importe, 0), null);

  const fakeStorage = {
    getItem: (k) => (k === "erp_balanza_modo" ? "importe" : null),
  };
  assert.equal(resolveBalanzaModo(null, fakeStorage), "importe");
  assert.equal(resolveBalanzaModo(null, null), "gramos");
});

test("carrito POS aplica cantidad_mili de balanza sin pedir foco manual", () => {
  const cart = createCartState();
  const pan = {
    id: 42,
    nombre: "Pan Lactal Artesanal",
    precio_venta_centavos: 400000,
    permite_fraccion: true,
  };

  const r1 = cart.addOrIncrement(pan, 350);
  assert.equal(r1.focusQty, false);
  assert.equal(r1.item.cantidad_mili, 350);

  const r2 = cart.addOrIncrement(pan, 150);
  assert.equal(r2.focusQty, false);
  assert.equal(r2.item.cantidad_mili, 500);
});

test("buildNuevoClientePayload valida nombre, convierte límite en pesos a centavos sin parseFloat y formatea option", () => {
  const empty = buildNuevoClientePayload({ nombre: "   ", documento: "20-11111111-2" });
  assert.equal(empty.ok, false);
  assert.equal(empty.field, "nombre");

  const badLim = buildNuevoClientePayload({ nombre: "Juan", limitePesos: "abc" });
  assert.equal(badLim.ok, false);
  assert.equal(badLim.field, "limite");

  const ok = buildNuevoClientePayload({
    nombre: "  Ferretería Sur ",
    documento: " 30-71234567-9 ",
    telefono: " 11-5555-0000 ",
    limitePesos: "50.000,75",
  });
  assert.equal(ok.ok, true);
  assert.deepEqual(ok.payload, {
    nombre: "Ferretería Sur",
    documento: "30-71234567-9",
    telefono: "11-5555-0000",
    limite_credito_centavos: 5000075,
  });

  assert.equal(
    formatClienteOptionLabel({ nombre: "Ferretería Sur", documento: "30-71234567-9" }),
    "Ferretería Sur (30-71234567-9)"
  );
  assert.equal(
    formatClienteOptionLabel({ nombre: "Consumidor Final", documento: null }),
    "Consumidor Final"
  );
});

test("formatDocInternoVentaHtml genera detalle escapado de la venta con unidades y vuelto", () => {
  const html = formatDocInternoVentaHtml({
    venta_id: 42,
    total_centavos: 15000,
    medio_nombre: "Efectivo",
    vuelto_centavos: 5000,
    cliente_nombre: "Ferretería <Sur>",
    items: [
      {
        nombre: "Martillo",
        precio_venta_centavos: 15000,
        permite_fraccion: false,
        cantidad_mili: 1000,
        descuento_bp: 0,
      },
    ],
  });
  assert.match(html, /#42/);
  assert.match(html, /Efectivo/);
  assert.match(html, /Ferretería &lt;Sur&gt;/);
  assert.match(html, /1 UN/);
  assert.match(html, /\$ 150,00/);
  assert.match(html, /\$ 50,00/);
});

test("hidratarItemsDesdePedido y pedidoItemsCambiaron preservan precio congelado y detectan cambios", () => {
  const detalle = {
    pedido: { id: 7, estado: "EN_PROCESO", terminal_lock_id: "term-a" },
    items: [
      {
        producto_id: 1,
        producto_nombre: "Taladro",
        cantidad_mili: 1000,
        precio_unitario_centavos: 10000,
        descuento_bp: 0,
      },
      {
        producto_id: 2,
        producto_nombre: "Cable",
        cantidad_mili: 1500,
        precio_unitario_centavos: 2000,
        descuento_bp: 0,
      },
    ],
  };

  const hid = hidratarItemsDesdePedido(detalle);
  assert.equal(hid.items.length, 2);
  assert.equal(hid.items[0].precio_venta_centavos, 10000);
  assert.equal(hid.items[0].es_original, true);
  assert.equal(hid.items[0].permite_fraccion, false);
  assert.equal(hid.items[1].permite_fraccion, true);

  assert.equal(pedidoItemsCambiaron(hid.snapshot, hid.items), false);

  const editados = hid.items.map((it) =>
    it.producto_id === 1 ? { ...it, cantidad_mili: 2000 } : it
  );
  assert.equal(pedidoItemsCambiaron(hid.snapshot, editados), true);
  assert.equal(serializarItemsPedidoPayload(editados)[0].cantidad_mili, 2000);
});
