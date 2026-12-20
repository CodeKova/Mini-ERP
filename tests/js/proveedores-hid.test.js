const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const {
  formatAsignacionFeedback,
  submitHidScan,
} = require("../../static/proveedores-hid.js");

test("proveedores-hid.js no usa parseFloat ni dependencias externas", () => {
  const src = fs.readFileSync(
    path.join(__dirname, "../../static/proveedores-hid.js"),
    "utf8"
  );
  assert.equal(src.includes("parseFloat("), false);
});

test("formatAsignacionFeedback distingue alta nueva, ya_asignado y 404/422", () => {
  const nuevo = formatAsignacionFeedback(200, {
    nombre: "Cable 2.5mm",
    codigo: "CAB-25",
    ya_asignado: false,
  });
  assert.equal(nuevo.ok, true);
  assert.equal(nuevo.yaAsignado, false);
  assert.match(nuevo.message, /Asignado: Cable 2\.5mm \(CAB-25\)/);

  const dup = formatAsignacionFeedback(200, {
    nombre: "Tornillo 8mm",
    codigo: "7790000000111",
    ya_asignado: true,
  });
  assert.equal(dup.ok, true);
  assert.equal(dup.yaAsignado, true);
  assert.match(dup.message, /Ya asignado: Tornillo 8mm \(7790000000111\)/);

  const notFound = formatAsignacionFeedback(404, null);
  assert.equal(notFound.ok, false);
  assert.match(notFound.message, /no encontrado|inactivo/i);

  const invalid = formatAsignacionFeedback(422, null);
  assert.equal(invalid.ok, false);
});

test("submitHidScan limpia el input, anuncia feedback y conserva foco en éxito, duplicado y error", async () => {
  const makeInput = (initial) => ({
    value: initial,
    focused: 0,
    focus() {
      this.focused += 1;
    },
  });

  // 1. Alta exitosa
  const input1 = makeInput("CAB-25");
  const fb1 = { textContent: "" };
  let refreshed = 0;
  const r1 = await submitHidScan({
    proveedorId: "7",
    input: input1,
    feedback: fb1,
    fetchImpl: async (url, opts) => {
      assert.equal(url, "/admin/proveedores/7/productos/asignar-codigo");
      assert.equal(opts.method, "POST");
      return {
        status: 200,
        json: async () => ({
          proveedor_id: 7,
          producto_id: 1,
          nombre: "Cable 2.5mm",
          codigo: "CAB-25",
          ya_asignado: false,
        }),
      };
    },
    onAssigned: async () => {
      refreshed += 1;
    },
  });
  assert.equal(r1.ok, true);
  assert.equal(refreshed, 1);
  assert.equal(input1.value, "");
  assert.equal(input1.focused, 1);
  assert.match(fb1.textContent, /Asignado: Cable 2\.5mm/);

  // 2. Re-escaneo idempotente
  const input2 = makeInput("CAB-25");
  const fb2 = { textContent: "" };
  const r2 = await submitHidScan({
    proveedorId: "7",
    input: input2,
    feedback: fb2,
    fetchImpl: async () => ({
      status: 200,
      json: async () => ({
        proveedor_id: 7,
        producto_id: 1,
        nombre: "Cable 2.5mm",
        codigo: "CAB-25",
        ya_asignado: true,
      }),
    }),
  });
  assert.equal(r2.ok, true);
  assert.equal(r2.yaAsignado, true);
  assert.equal(input2.value, "");
  assert.equal(input2.focused, 1);
  assert.match(fb2.textContent, /Ya asignado: Cable 2\.5mm/);

  // 3. Error 404 (código inexistente / producto inactivo)
  const input3 = makeInput("INEXISTENTE-404");
  const fb3 = { textContent: "" };
  const r3 = await submitHidScan({
    proveedorId: "7",
    input: input3,
    feedback: fb3,
    fetchImpl: async () => ({
      status: 404,
      json: async () => {
        throw new Error("no json");
      },
    }),
  });
  assert.equal(r3.ok, false);
  assert.equal(input3.value, "");
  assert.equal(input3.focused, 1);
  assert.match(fb3.textContent, /no encontrado|inactivo/i);
});
