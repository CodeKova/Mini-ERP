const test = require("node:test");
const assert = require("node:assert/strict");

const {
  createHidStateMachine,
  createCartState,
  resolveMaxIntervalMs,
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
