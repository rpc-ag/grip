import test from "node:test";
import assert from "node:assert/strict";

import {
  ULID_PATTERN,
  createTunnelValidationErrors,
  mapControlErrorEnvelope,
} from "../dist/assets/app-core.js";

test("createTunnelValidationErrors validates required fields", () => {
  const errors = createTunnelValidationErrors({
    name_trimmed: "",
    destination_port_raw: "",
    destination_port: Number.NaN,
    tunnel_id: "",
  });

  assert.equal(errors.name, "Name is required.");
  assert.equal(errors.destination_port, "Destination port is required.");
  assert.equal(errors.tunnel_id, "");
});

test("createTunnelValidationErrors validates name and port formats", () => {
  const errors = createTunnelValidationErrors({
    name_trimmed: "invalid name",
    destination_port_raw: "12.5",
    destination_port: Number.NaN,
    tunnel_id: "",
  });

  assert.equal(errors.name, "Use letters, numbers, or hyphens only.");
  assert.equal(errors.destination_port, "Destination port must be a whole number.");
});

test("createTunnelValidationErrors validates ULID format", () => {
  const errors = createTunnelValidationErrors({
    name_trimmed: "edge-tunnel",
    destination_port_raw: "8080",
    destination_port: 8080,
    tunnel_id: "not-a-valid-ulid",
  });

  assert.equal(errors.tunnel_id, "Tunnel ID must be a valid ULID.");
});

test("createTunnelValidationErrors accepts valid payload", () => {
  const validUlid = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
  const errors = createTunnelValidationErrors({
    name_trimmed: "edge-http",
    destination_port_raw: "8080",
    destination_port: 8080,
    tunnel_id: validUlid.toLowerCase(),
  });

  assert.deepEqual(errors, {
    name: "",
    destination_port: "",
    tunnel_id: "",
  });
});

test("ULID_PATTERN matches valid ULID and rejects invalid one", () => {
  assert.equal(ULID_PATTERN.test("01ARZ3NDEKTSV4RRFFQ69G5FAV"), true);
  assert.equal(ULID_PATTERN.test("Z1ARZ3NDEKTSV4RRFFQ69G5FAV"), false);
});

test("mapControlErrorEnvelope maps and sanitizes envelope fields", () => {
  const mapped = mapControlErrorEnvelope({
    status: 409,
    fallbackMessage: "Create tunnel failed",
    payload: {
      error: {
        message: "  Duplicate tunnel\t",
        code: "control.invalid<script>",
        help: " Retry with a new id\n",
      },
    },
  });

  assert.deepEqual(mapped, {
    message: "Duplicate tunnel",
    code: "CONTROL.INVALID_SCRIPT_",
    help: "Retry with a new id",
  });
});

test("mapControlErrorEnvelope falls back when payload is missing", () => {
  const mapped = mapControlErrorEnvelope({
    status: 503,
    fallbackMessage: "Tunnel list unavailable",
    payload: null,
  });

  assert.deepEqual(mapped, {
    message: "Tunnel list unavailable (503)",
    code: "HTTP_503",
    help: "",
  });
});
