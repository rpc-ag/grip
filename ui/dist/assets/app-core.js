export const ULID_PATTERN = /^[0-7][0-9A-HJKMNP-TV-Z]{25}$/i;
export const MAX_UI_TEXT_LENGTH = 240;

export const sanitizeUiText = (value, maxLength = MAX_UI_TEXT_LENGTH) => {
  const source = String(value ?? "");
  const withoutControls = source.replace(/[\u0000-\u001f\u007f]/g, " ");
  const collapsed = withoutControls.replace(/\s+/g, " ").trim();
  if (!collapsed) return "";
  const safeMaxLength =
    Number.isInteger(maxLength) && maxLength > 0 ? maxLength : MAX_UI_TEXT_LENGTH;
  return collapsed.slice(0, safeMaxLength);
};

export const sanitizeErrorCode = (value) => {
  const normalized = sanitizeUiText(value, 80).toUpperCase();
  if (!normalized) return "";
  const cleaned = normalized.replace(/[^A-Z0-9_.:-]/g, "_");
  return cleaned.slice(0, 80);
};

export const createTunnelValidationErrors = (values = {}) => {
  const nameTrimmed = sanitizeUiText(values.name_trimmed ?? values.name, 96);
  const destinationPortRaw = String(values.destination_port_raw ?? "");
  const destinationPortParsed = Number.parseInt(destinationPortRaw, 10);
  const destinationPort = Number.isInteger(values.destination_port)
    ? values.destination_port
    : destinationPortParsed;
  const tunnelId = String(values.tunnel_id ?? "")
    .trim()
    .toLowerCase();

  const errors = {
    name: "",
    destination_port: "",
    tunnel_id: "",
  };

  if (!nameTrimmed) {
    errors.name = "Name is required.";
  } else if (!/^[A-Za-z0-9-]+$/.test(nameTrimmed)) {
    errors.name = "Use letters, numbers, or hyphens only.";
  }

  if (!destinationPortRaw.trim()) {
    errors.destination_port = "Destination port is required.";
  } else if (!/^\d+$/.test(destinationPortRaw.trim())) {
    errors.destination_port = "Destination port must be a whole number.";
  } else if (
    !Number.isInteger(destinationPort) ||
    destinationPort < 1 ||
    destinationPort > 65535
  ) {
    errors.destination_port = "Destination port must be between 1 and 65535.";
  }

  if (tunnelId && !ULID_PATTERN.test(tunnelId)) {
    errors.tunnel_id = "Tunnel ID must be a valid ULID.";
  }

  return errors;
};

export const mapControlErrorEnvelope = ({ status, fallbackMessage, payload } = {}) => {
  const safeStatus = Number.isInteger(status) && status > 0 ? status : 0;
  const fallbackCode = safeStatus > 0 ? `HTTP_${safeStatus}` : "HTTP_UNKNOWN";
  const fallbackLabel = sanitizeUiText(fallbackMessage, 120) || "Request failed";

  let message = safeStatus > 0 ? `${fallbackLabel} (${safeStatus})` : fallbackLabel;
  let code = fallbackCode;
  let help = "";

  const envelope = payload?.error;
  if (typeof envelope?.message === "string" && envelope.message.trim()) {
    message = sanitizeUiText(envelope.message, 280);
  }
  if (typeof envelope?.code === "string" && envelope.code.trim()) {
    code = sanitizeErrorCode(envelope.code);
  }
  if (typeof envelope?.help === "string" && envelope.help.trim()) {
    help = sanitizeUiText(envelope.help, 280);
  }

  return {
    message: message || (safeStatus > 0 ? `${fallbackLabel} (${safeStatus})` : fallbackLabel),
    code: sanitizeErrorCode(code) || sanitizeErrorCode(fallbackCode),
    help,
  };
};
