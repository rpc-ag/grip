import {
  createTunnelValidationErrors,
  mapControlErrorEnvelope,
  sanitizeErrorCode,
  sanitizeUiText,
} from "./app-core.js";

const EDGE_UI_SHELL_MARKER = "Edge UI shell loaded";
const TUNNELS_ROUTE = "/ui/api/tunnels";
const UI_SESSION_LOGIN_ROUTE = "/ui/api/session/login";
const UI_SESSION_WHOAMI_ROUTE = "/ui/api/session/whoami";
const UI_SESSION_LOGOUT_ROUTE = "/ui/api/session/logout";
const UI_SESSION_CSRF_HEADER = "X-Grip-Csrf-Token";
const POLL_INTERVAL_MS = 5000;
const MANUAL_REFRESH_DEBOUNCE_MS = 900;
const SUCCESS_TOAST_DISMISS_MS = 4000;
const ERROR_TOAST_DEDUPE_WINDOW_MS = 15000;
const CREATE_IDEMPOTENCY_PREFIX = "ui-create";
const DELETE_IDEMPOTENCY_PREFIX = "ui-delete";
const TUNNELING_GUIDE_URL = "https://github.com/rpc-ag/grip/blob/main/docs/edge-ui.md";
const DEFAULT_PUBLIC_TUNNEL_DOMAIN = "shared.grip.test";

const root = document.getElementById("app");

if (!root) {
  // Keep marker in bundle output for smoke tests.
  console.debug(EDGE_UI_SHELL_MARKER);
} else {
  root.innerHTML = `
    <div class="shell">
      <header class="shell__header">
        <div>
          <h1 class="shell__title">Edge UI</h1>
          <p class="shell__subtitle">Edge UI shell</p>
        </div>
        <div id="shell-header-right" class="shell__header-right">
          <div class="shell__controls">
            <label class="shell__toggle">
              <input id="auto-refresh-toggle" type="checkbox" checked />
              Auto-refresh:
              <span id="auto-refresh-state" class="shell__toggle-state">ON</span>
            </label>
            <button id="manual-refresh" type="button" aria-label="Refresh tunnels">
              <span class="shell__refresh-icon" aria-hidden="true">↻</span>
            </button>
          </div>
          <div class="shell__session">
            <span id="session-owner" class="shell__session-owner">User: loading...</span>
            <button id="session-logout" type="button">Logout</button>
          </div>
          <p class="shell__updated">
            Last updated:
            <time id="last-updated" datetime="">Never</time>
          </p>
        </div>
      </header>
      <main>
        <section id="session-login-card" class="auth-card" hidden>
          <h2 class="auth-card__title">Login required</h2>
          <p class="auth-card__description">Enter a bearer token to manage tunnels.</p>
          <form id="session-login-form" class="auth-card__form">
            <label for="session-login-token">Bearer token</label>
            <input id="session-login-token" type="password" autocomplete="off" />
            <div class="auth-card__actions">
              <button id="session-login-submit" type="submit">Login</button>
            </div>
          </form>
          <p id="session-login-error" class="auth-card__error" hidden></p>
        </section>
        <div id="page-header" class="page-header">
          <div class="page-header__title-wrap">
            <h2 class="page-header__title">Tunnels</h2>
            <span id="tunnel-count-badge" class="page-header__count">0</span>
          </div>
          <button id="create-tunnel-button" type="button" class="page-header__create">
            + Create Tunnel (CLI)
          </button>
        </div>
        <p id="tunnel-summary" class="shell__summary">Loading tunnels...</p>
        <div id="tunnel-list-controls" class="shell__list-controls">
          <label class="shell__filter" for="tunnel-filter">
            Filter:
            <input
              id="tunnel-filter"
              type="search"
              placeholder="name, id, protocol, port"
              autocomplete="off"
            />
          </label>
          <label class="shell__sort" for="tunnel-sort">
            Sort:
            <select id="tunnel-sort">
              <option value="name-asc">Name (A-Z)</option>
              <option value="name-desc">Name (Z-A)</option>
              <option value="protocol-asc">Protocol (A-Z)</option>
              <option value="protocol-desc">Protocol (Z-A)</option>
            </select>
          </label>
        </div>
        <div id="tunnel-table-wrap" class="tunnel-list">
          <table class="tunnel-table">
            <thead>
              <tr>
                <th scope="col" class="col-status">Status</th>
                <th scope="col" class="col-name">Name</th>
                <th scope="col" class="col-id">ID</th>
                <th scope="col" class="col-route">Protocol + Port</th>
                <th scope="col" class="col-url">Public URL</th>
                <th scope="col" class="col-actions">Actions</th>
              </tr>
            </thead>
            <tbody id="tunnel-rows" aria-live="polite"></tbody>
          </table>
        </div>
        <section id="tunnel-empty-state" class="empty-state" hidden>
          <div class="empty-state__icon" aria-hidden="true"></div>
          <h2 id="empty-state-title" class="empty-state__title">No tunnels configured</h2>
          <p id="empty-state-description" class="empty-state__description">
            Tunnels are created and connected from the grip CLI.
          </p>
          <div class="empty-state__actions">
            <button id="empty-create-tunnel" type="button">How to create with grip</button>
            <a href="${TUNNELING_GUIDE_URL}" target="_blank" rel="noopener noreferrer">
              Read the tunneling guide
            </a>
          </div>
        </section>
      </main>
      <section
        id="toast-region"
        class="toast-region"
        aria-live="polite"
        aria-relevant="additions"
      ></section>
      <section id="create-drawer" class="drawer" hidden>
        <div id="create-drawer-backdrop" class="drawer__backdrop"></div>
        <aside
          id="create-drawer-panel"
          class="drawer__panel"
          role="dialog"
          aria-modal="true"
          aria-labelledby="create-drawer-title"
        >
          <div class="drawer__header">
            <h3 id="create-drawer-title" class="drawer__title">Create tunnels via grip CLI</h3>
            <button
              id="create-drawer-close"
              type="button"
              class="drawer__close"
              aria-label="Close create tunnel drawer"
            >
              ×
            </button>
          </div>
          <div class="drawer__body">
            <p class="drawer__description">
              Tunnel creation from Edge UI is disabled. Create and connect tunnels from the grip
              CLI, then use this dashboard for visibility and deletion.
            </p>
            <ol class="drawer__steps">
              <li>
                Authenticate your CLI:
                <code>grip login --token &lt;TOKEN&gt;</code>
              </li>
              <li>
                Create and connect an HTTP tunnel:
                <code>grip http 3000</code>
              </li>
              <li>
                Create and connect a TCP tunnel:
                <code>grip tcp 5432</code>
              </li>
            </ol>
            <p class="drawer__hint">
              Optional: reserve a specific tunnel ID with
              <code>--tunnel-id 01khnmrv31bsawtp3k4t0p44dv</code>.
            </p>
            <p class="drawer__hint">
              After running the command, return here and click Refresh to load the tunnel list.
            </p>
            <div class="drawer__actions">
              <button id="create-cancel" type="button">Close</button>
            </div>
          </div>
        </aside>
      </section>
      <section id="delete-modal" class="modal" hidden>
        <div id="delete-modal-backdrop" class="modal__backdrop"></div>
        <div
          id="delete-modal-panel"
          class="modal__panel modal__panel--danger"
          role="dialog"
          aria-modal="true"
          aria-labelledby="delete-modal-title"
          aria-describedby="delete-modal-description"
        >
          <div class="modal__header">
            <h3 id="delete-modal-title" class="modal__title">Delete tunnel?</h3>
            <button
              id="delete-modal-close"
              type="button"
              class="modal__close"
              aria-label="Close delete confirmation"
            >
              ×
            </button>
          </div>
          <p id="delete-modal-description" class="modal__description">
            This action cannot be undone. All active connections will be dropped immediately.
          </p>
          <p id="delete-modal-impact" class="modal__impact"></p>
          <label class="modal__confirm-label" for="delete-modal-confirm-input">
            To confirm, type the tunnel name:
            <code id="delete-modal-confirm-name"></code>
          </label>
          <input
            id="delete-modal-confirm-input"
            type="text"
            autocomplete="off"
            spellcheck="false"
          />
          <p class="modal__confirm-note">
            Paste remains enabled to preserve accessibility; exact name match is required.
          </p>
          <div class="modal__actions">
            <button id="delete-modal-cancel" type="button">Cancel</button>
            <button id="delete-modal-confirm" type="button" class="modal__delete" disabled>
              Delete tunnel
            </button>
          </div>
        </div>
      </section>
    </div>
  `;

  const lastUpdatedEl = document.getElementById("last-updated");
  const summaryEl = document.getElementById("tunnel-summary");
  const tunnelCountBadgeEl = document.getElementById("tunnel-count-badge");
  const createTunnelButtonEl = document.getElementById("create-tunnel-button");
  const filterInputEl = document.getElementById("tunnel-filter");
  const sortSelectEl = document.getElementById("tunnel-sort");
  const tunnelTableWrapEl = document.getElementById("tunnel-table-wrap");
  const tunnelRowsEl = document.getElementById("tunnel-rows");
  const emptyStateEl = document.getElementById("tunnel-empty-state");
  const emptyStateTitleEl = document.getElementById("empty-state-title");
  const emptyStateDescriptionEl = document.getElementById("empty-state-description");
  const emptyCreateTunnelEl = document.getElementById("empty-create-tunnel");
  const autoRefreshToggleEl = document.getElementById("auto-refresh-toggle");
  const autoRefreshStateEl = document.getElementById("auto-refresh-state");
  const manualRefreshEl = document.getElementById("manual-refresh");
  const shellHeaderRightEl = document.getElementById("shell-header-right");
  const pageHeaderEl = document.getElementById("page-header");
  const listControlsEl = document.getElementById("tunnel-list-controls");
  const sessionOwnerEl = document.getElementById("session-owner");
  const sessionLogoutEl = document.getElementById("session-logout");
  const loginCardEl = document.getElementById("session-login-card");
  const loginFormEl = document.getElementById("session-login-form");
  const loginTokenInputEl = document.getElementById("session-login-token");
  const loginSubmitEl = document.getElementById("session-login-submit");
  const loginErrorEl = document.getElementById("session-login-error");
  const toastRegionEl = document.getElementById("toast-region");
  const createDrawerEl = document.getElementById("create-drawer");
  const createDrawerBackdropEl = document.getElementById("create-drawer-backdrop");
  const createDrawerPanelEl = document.getElementById("create-drawer-panel");
  const createDrawerCloseEl = document.getElementById("create-drawer-close");
  const createFormEl = document.getElementById("create-form");
  const createNameInputEl = document.getElementById("create-name-input");
  const createProtocolHttpEl = document.getElementById("create-protocol-http");
  const createProtocolTcpEl = document.getElementById("create-protocol-tcp");
  const createPortInputEl = document.getElementById("create-port-input");
  const createAdvancedEl = document.getElementById("create-advanced");
  const createTunnelIdInputEl = document.getElementById("create-tunnel-id-input");
  const createNameErrorEl = document.getElementById("create-error-name");
  const createPortErrorEl = document.getElementById("create-error-port");
  const createTunnelIdErrorEl = document.getElementById("create-error-tunnel-id");
  const createCancelEl = document.getElementById("create-cancel");
  const createSubmitEl = document.getElementById("create-submit");
  const deleteModalEl = document.getElementById("delete-modal");
  const deleteModalBackdropEl = document.getElementById("delete-modal-backdrop");
  const deleteModalPanelEl = document.getElementById("delete-modal-panel");
  const deleteModalCloseEl = document.getElementById("delete-modal-close");
  const deleteModalTitleEl = document.getElementById("delete-modal-title");
  const deleteModalImpactEl = document.getElementById("delete-modal-impact");
  const deleteModalConfirmNameEl = document.getElementById("delete-modal-confirm-name");
  const deleteModalConfirmInputEl = document.getElementById("delete-modal-confirm-input");
  const deleteModalCancelEl = document.getElementById("delete-modal-cancel");
  const deleteModalConfirmEl = document.getElementById("delete-modal-confirm");
  const tunnelRowsById = new Map();
  let tunnelCache = [];
  let activeFilterQuery = "";
  let activeSortKey = "name-asc";
  let pollTimer = null;
  let loadInFlight = false;
  let manualRefreshTimer = null;
  let sessionLoadInFlight = false;
  let loginInFlight = false;
  let logoutInFlight = false;
  let sessionCsrfToken = "";
  let sessionOwnerId = "";
  let isAuthenticated = false;
  let toastSequence = 0;
  const recentErrorToastAt = new Map();
  let createFlowInFlight = false;
  let createTriggerEl = null;
  const createTouchedFields = {
    name: false,
    destination_port: false,
    tunnel_id: false,
  };
  let deleteFlowInFlight = false;
  let deleteTarget = null;
  let deleteTriggerEl = null;
  let initialLoadPending = true;

  const setLastUpdated = (timestamp) => {
    if (!lastUpdatedEl) return;
    const iso = timestamp.toISOString();
    lastUpdatedEl.setAttribute("datetime", iso);
    lastUpdatedEl.textContent = timestamp.toLocaleString();
  };

  const setSummary = (text) => {
    if (!summaryEl) return;
    summaryEl.textContent = sanitizeUiText(text, 280);
  };

  const setTunnelCount = (count) => {
    if (!tunnelCountBadgeEl) return;
    tunnelCountBadgeEl.textContent = String(count);
    tunnelCountBadgeEl.setAttribute("aria-label", `${count} tunnels total`);
  };

  const setAutoRefreshState = (enabled) => {
    if (!autoRefreshStateEl) return;
    autoRefreshStateEl.textContent = enabled ? "ON" : "OFF";
    autoRefreshStateEl.className = enabled
      ? "shell__toggle-state shell__toggle-state--on"
      : "shell__toggle-state shell__toggle-state--off";
  };

  const setSessionOwner = (ownerId) => {
    if (!sessionOwnerEl) return;
    const normalizedOwnerId = sanitizeUiText(ownerId, 96);
    if (!normalizedOwnerId) {
      sessionOwnerEl.textContent = "User: anonymous";
      return;
    }
    sessionOwnerEl.textContent = `User: ${normalizedOwnerId}`;
  };

  const setLogoutEnabled = (enabled) => {
    if (!sessionLogoutEl) return;
    sessionLogoutEl.disabled = !enabled;
  };

  const setLoginError = (message) => {
    if (!loginErrorEl) return;
    const normalized = sanitizeUiText(message, 220);
    loginErrorEl.textContent = normalized;
    loginErrorEl.hidden = normalized.length === 0;
  };

  const setLoginPending = (enabled) => {
    if (loginSubmitEl) {
      loginSubmitEl.disabled = enabled;
      loginSubmitEl.textContent = enabled ? "Logging in..." : "Login";
    }
    if (loginTokenInputEl) {
      loginTokenInputEl.disabled = enabled;
    }
  };

  const setAuthenticatedState = (authenticated) => {
    isAuthenticated = authenticated;
    if (loginCardEl) {
      loginCardEl.hidden = authenticated;
    }
    if (shellHeaderRightEl) {
      shellHeaderRightEl.hidden = !authenticated;
    }
    if (pageHeaderEl) {
      pageHeaderEl.hidden = !authenticated;
    }
    if (summaryEl) {
      summaryEl.hidden = !authenticated;
    }
    if (listControlsEl) {
      listControlsEl.hidden = !authenticated;
    }
    if (autoRefreshToggleEl) {
      autoRefreshToggleEl.disabled = !authenticated;
      if (!authenticated) {
        autoRefreshToggleEl.checked = false;
        setAutoRefreshState(false);
      }
    }
    if (manualRefreshEl) {
      manualRefreshEl.disabled = !authenticated;
    }
    if (createTunnelButtonEl) {
      createTunnelButtonEl.disabled = !authenticated;
    }
    if (emptyCreateTunnelEl) {
      emptyCreateTunnelEl.disabled = !authenticated;
    }
    if (!authenticated) {
      if (tunnelTableWrapEl) {
        tunnelTableWrapEl.hidden = true;
      }
      if (emptyStateEl) {
        emptyStateEl.hidden = true;
      }
      if (tunnelRowsEl) {
        tunnelRowsEl.replaceChildren();
      }
      tunnelRowsById.clear();
      setTunnelCount(0);
      setSummary("");
      if (createDrawerEl) {
        createDrawerEl.hidden = true;
      }
      if (deleteModalEl) {
        deleteModalEl.hidden = true;
      }
      deleteTarget = null;
      deleteFlowInFlight = false;
      syncBodyOverlayState();
      stopPolling();
    }
  };

  const pruneRecentErrorToasts = () => {
    const now = Date.now();
    for (const [key, timestamp] of recentErrorToastAt.entries()) {
      if (now - timestamp > ERROR_TOAST_DEDUPE_WINDOW_MS) {
        recentErrorToastAt.delete(key);
      }
    }
  };

  const shouldShowErrorToast = (dedupeKey) => {
    if (!dedupeKey) return true;
    pruneRecentErrorToasts();
    const now = Date.now();
    const previous = recentErrorToastAt.get(dedupeKey);
    if (typeof previous === "number" && now - previous < ERROR_TOAST_DEDUPE_WINDOW_MS) {
      return false;
    }
    recentErrorToastAt.set(dedupeKey, now);
    return true;
  };

  const fallbackCopyText = (value) => {
    const textarea = document.createElement("textarea");
    textarea.value = value;
    textarea.setAttribute("readonly", "readonly");
    textarea.style.position = "fixed";
    textarea.style.left = "-9999px";
    document.body.appendChild(textarea);
    textarea.select();
    let copied = false;
    try {
      copied = document.execCommand("copy");
    } finally {
      document.body.removeChild(textarea);
    }
    return copied;
  };

  const copyText = async (value) => {
    const text = String(value || "").trim();
    if (!text) return false;
    if (window.isSecureContext && navigator.clipboard?.writeText) {
      try {
        await navigator.clipboard.writeText(text);
        return true;
      } catch (_error) {
        return fallbackCopyText(text);
      }
    }
    return fallbackCopyText(text);
  };

  const removeToast = (toastId) => {
    if (!toastRegionEl) return;
    const toast = toastRegionEl.querySelector(`[data-toast-id="${toastId}"]`);
    if (toast?.parentElement) {
      toast.parentElement.removeChild(toast);
    }
  };

  const createToast = ({
    type,
    message,
    code = "",
    help = "",
    autoDismissMs = 0,
    dedupeKey = "",
  }) => {
    if (!toastRegionEl) return;
    if (type === "error" && !shouldShowErrorToast(dedupeKey)) return;
    const safeMessage =
      sanitizeUiText(message, 280) || (type === "error" ? "Unexpected error." : "Done.");
    const safeCode = sanitizeErrorCode(code);
    const safeHelp = sanitizeUiText(help, 280);

    toastSequence += 1;
    const toastId = `toast-${toastSequence}`;
    const toastEl = document.createElement("div");
    toastEl.className = `toast toast--${type}`;
    toastEl.setAttribute("data-toast-id", toastId);
    toastEl.setAttribute("role", type === "error" ? "alert" : "status");

    const bodyEl = document.createElement("div");
    bodyEl.className = "toast__body";
    const messageEl = document.createElement("p");
    messageEl.className = "toast__message";
    messageEl.textContent = safeMessage;
    bodyEl.appendChild(messageEl);

    if (type === "error" && safeCode) {
      const metaEl = document.createElement("div");
      metaEl.className = "toast__meta";
      const codeEl = document.createElement("code");
      codeEl.className = "toast__code";
      codeEl.textContent = safeCode;
      const copyCodeEl = document.createElement("button");
      copyCodeEl.type = "button";
      copyCodeEl.className = "toast__copy-code";
      copyCodeEl.textContent = "Copy code";
      copyCodeEl.addEventListener("click", async () => {
        const copied = await copyText(safeCode);
        copyCodeEl.textContent = copied ? "Copied" : "Copy failed";
        window.setTimeout(() => {
          copyCodeEl.textContent = "Copy code";
        }, 1000);
      });
      metaEl.appendChild(codeEl);
      metaEl.appendChild(copyCodeEl);
      bodyEl.appendChild(metaEl);
    }

    if (type === "error" && safeHelp) {
      const helpEl = document.createElement("p");
      helpEl.className = "toast__help";
      helpEl.textContent = safeHelp;
      bodyEl.appendChild(helpEl);
    }

    const closeEl = document.createElement("button");
    closeEl.type = "button";
    closeEl.className = "toast__close";
    closeEl.setAttribute("aria-label", "Dismiss notification");
    closeEl.textContent = "×";
    closeEl.addEventListener("click", () => {
      removeToast(toastId);
    });

    toastEl.appendChild(bodyEl);
    toastEl.appendChild(closeEl);
    toastRegionEl.prepend(toastEl);

    if (autoDismissMs > 0) {
      window.setTimeout(() => {
        removeToast(toastId);
      }, autoDismissMs);
    }
  };

  const showSuccessToast = (message) => {
    createToast({
      type: "success",
      message,
      autoDismissMs: SUCCESS_TOAST_DISMISS_MS,
    });
  };

  const showErrorToast = ({ message, code, help, dedupeKey }) => {
    createToast({
      type: "error",
      message,
      code,
      help,
      dedupeKey,
    });
  };

  const parseControlErrorResponse = async (response, fallbackMessage) => {
    let payload = null;
    try {
      payload = await response.json();
    } catch (_error) {
      // Keep default fallback error mapping when response body is not JSON.
    }
    return mapControlErrorEnvelope({
      status: response.status,
      fallbackMessage,
      payload,
    });
  };

  const focusableElements = (container) => {
    if (!(container instanceof HTMLElement)) return [];
    const candidates = container.querySelectorAll(
      'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'
    );
    return [...candidates].filter((element) => {
      if (!(element instanceof HTMLElement)) return false;
      if (element.hasAttribute("hidden")) return false;
      return element.getClientRects().length > 0;
    });
  };

  const trapFocusInContainer = (container, event) => {
    if (!(container instanceof HTMLElement)) return false;
    if (event.key !== "Tab") return false;
    const focusables = focusableElements(container);
    if (focusables.length === 0) {
      event.preventDefault();
      return true;
    }

    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    const active = document.activeElement;
    const activeInside = active instanceof Node && container.contains(active);

    if (event.shiftKey) {
      if (!activeInside || active === first) {
        event.preventDefault();
        last.focus();
        return true;
      }
      return false;
    }

    if (!activeInside || active === last) {
      event.preventDefault();
      first.focus();
      return true;
    }
    return false;
  };

  const generateIdempotencyKey = (prefix) => {
    const safePrefix = String(prefix || "ui-action").trim() || "ui-action";
    if (globalThis.crypto?.randomUUID) {
      return `${safePrefix}-${globalThis.crypto.randomUUID()}`;
    }
    return `${safePrefix}-${Date.now()}-${Math.floor(Math.random() * 1e6)}`;
  };

  const createDrawerOpen = () => Boolean(createDrawerEl && !createDrawerEl.hidden);
  const deleteModalOpen = () => Boolean(deleteModalEl && !deleteModalEl.hidden);

  const syncBodyOverlayState = () => {
    const shouldLock = createDrawerOpen() || deleteModalOpen();
    document.body.classList.toggle("modal-open", shouldLock);
  };

  const createProtocolValue = () => {
    if (createProtocolTcpEl?.checked) return "tcp";
    return "http";
  };

  const setCreateFieldError = (field, message) => {
    const errorMap = {
      name: createNameErrorEl,
      destination_port: createPortErrorEl,
      tunnel_id: createTunnelIdErrorEl,
    };
    const errorEl = errorMap[field];
    if (!errorEl) return;
    const text = sanitizeUiText(message, 180);
    errorEl.textContent = text;
    errorEl.hidden = text.length === 0;
  };

  const normalizedCreateFormValues = () => {
    const rawName = String(createNameInputEl?.value || "");
    const rawPort = String(createPortInputEl?.value || "");
    const rawTunnelId = String(createTunnelIdInputEl?.value || "");
    const destinationPort = Number.parseInt(rawPort, 10);
    return {
      name_trimmed: rawName.trim(),
      name: rawName.trim().toLowerCase(),
      protocol: createProtocolValue(),
      destination_port: destinationPort,
      destination_port_raw: rawPort,
      tunnel_id: rawTunnelId.trim().toLowerCase(),
    };
  };

  const createValidationErrors = () => {
    return createTunnelValidationErrors(normalizedCreateFormValues());
  };

  const createFormValid = () => {
    const errors = createValidationErrors();
    return !errors.name && !errors.destination_port && !errors.tunnel_id;
  };

  const syncCreateSubmitState = () => {
    if (!createSubmitEl) return;
    createSubmitEl.disabled = !createFormValid() || createFlowInFlight;
  };

  const renderCreateValidation = ({ forceAll = false } = {}) => {
    const errors = createValidationErrors();
    const shouldShowName = forceAll || createTouchedFields.name;
    const shouldShowPort = forceAll || createTouchedFields.destination_port;
    const shouldShowTunnelId = forceAll || createTouchedFields.tunnel_id;
    setCreateFieldError("name", shouldShowName ? errors.name : "");
    setCreateFieldError("destination_port", shouldShowPort ? errors.destination_port : "");
    setCreateFieldError("tunnel_id", shouldShowTunnelId ? errors.tunnel_id : "");
    syncCreateSubmitState();
    return errors;
  };

  const resetCreateForm = () => {
    if (createFormEl) {
      createFormEl.reset();
    }
    if (createProtocolHttpEl) {
      createProtocolHttpEl.checked = true;
    }
    if (createAdvancedEl) {
      createAdvancedEl.open = false;
    }
    createTouchedFields.name = false;
    createTouchedFields.destination_port = false;
    createTouchedFields.tunnel_id = false;
    createFlowInFlight = false;
    if (createSubmitEl) {
      createSubmitEl.textContent = "Create Tunnel";
    }
    if (createCancelEl) {
      createCancelEl.disabled = false;
    }
    if (createDrawerCloseEl) {
      createDrawerCloseEl.disabled = false;
    }
    setCreateFieldError("name", "");
    setCreateFieldError("destination_port", "");
    setCreateFieldError("tunnel_id", "");
    syncCreateSubmitState();
  };

  const openCreateDrawer = () => {
    if (!createDrawerEl) return;
    if (deleteModalOpen()) return;
    resetCreateForm();
    createDrawerEl.hidden = false;
    syncBodyOverlayState();
    window.requestAnimationFrame(() => {
      if (createDrawerCloseEl instanceof HTMLElement) {
        createDrawerCloseEl.focus();
        return;
      }
      if (createCancelEl instanceof HTMLElement) {
        createCancelEl.focus();
      }
    });
  };

  const closeCreateDrawer = ({ restoreFocus = true } = {}) => {
    if (!createDrawerEl || createFlowInFlight) return;
    createDrawerEl.hidden = true;
    resetCreateForm();
    syncBodyOverlayState();
    if (restoreFocus && createTriggerEl instanceof HTMLElement) {
      createTriggerEl.focus();
    }
    createTriggerEl = null;
  };

  const performCreateTunnel = async () => {
    if (createFlowInFlight) return;
    const errors = renderCreateValidation({ forceAll: true });
    if (errors.name || errors.destination_port || errors.tunnel_id) return;

    const values = normalizedCreateFormValues();
    const payload = {
      name: values.name,
      protocol: values.protocol,
      destination_port: values.destination_port,
    };
    if (values.tunnel_id) {
      payload.tunnel_id = values.tunnel_id;
    }

    createFlowInFlight = true;
    if (createSubmitEl) {
      createSubmitEl.textContent = "Creating...";
    }
    if (createCancelEl) {
      createCancelEl.disabled = true;
    }
    if (createDrawerCloseEl) {
      createDrawerCloseEl.disabled = true;
    }
    syncCreateSubmitState();

    const headers = {
      "Content-Type": "application/json",
      "Idempotency-Key": generateIdempotencyKey(CREATE_IDEMPOTENCY_PREFIX),
    };
    if (sessionCsrfToken) {
      headers[UI_SESSION_CSRF_HEADER] = sessionCsrfToken;
    }

    try {
      const response = await fetch(TUNNELS_ROUTE, {
        method: "POST",
        credentials: "include",
        headers,
        body: JSON.stringify(payload),
      });
      if (!response.ok) {
        const error = await parseControlErrorResponse(response, "Create tunnel failed");
        showErrorToast({
          ...error,
          dedupeKey: `create-tunnel:${error.code}`,
        });
        return;
      }

      let createdName = payload.name;
      try {
        const responsePayload = await response.json();
        const serverTunnelName = responsePayload?.tunnel?.name;
        if (typeof serverTunnelName === "string" && serverTunnelName.trim()) {
          createdName = serverTunnelName.trim();
        }
      } catch (_error) {
        // No-op when server returns empty body or non-JSON.
      }
      showSuccessToast(`Created tunnel ${createdName}`);
      createFlowInFlight = false;
      closeCreateDrawer();
      await loadTunnels();
      return;
    } catch (_error) {
      showErrorToast({
        message: "Create tunnel failed (network error)",
        code: "CONTROL_NETWORK_ERROR",
        help: "Check connectivity to the edge adapter and retry.",
        dedupeKey: "create-tunnel:network",
      });
    } finally {
      if (createDrawerOpen()) {
        createFlowInFlight = false;
        if (createSubmitEl) {
          createSubmitEl.textContent = "Create Tunnel";
        }
        if (createCancelEl) {
          createCancelEl.disabled = false;
        }
        if (createDrawerCloseEl) {
          createDrawerCloseEl.disabled = false;
        }
        syncCreateSubmitState();
      }
    }
  };

  const expectedDeleteName = () => {
    if (!deleteTarget) return "";
    return String(deleteTarget.tunnel_name || "").trim();
  };

  const deleteConfirmationMatches = () => {
    if (!deleteTarget || !deleteModalConfirmInputEl) return false;
    return deleteModalConfirmInputEl.value === expectedDeleteName();
  };

  const syncDeleteConfirmState = () => {
    if (!deleteModalConfirmEl) return;
    deleteModalConfirmEl.disabled = !deleteConfirmationMatches() || deleteFlowInFlight;
  };

  const closeDeleteModal = ({ restoreFocus = true } = {}) => {
    if (!deleteModalEl) return;
    deleteModalEl.hidden = true;
    syncBodyOverlayState();
    deleteTarget = null;
    if (deleteModalConfirmInputEl) {
      deleteModalConfirmInputEl.value = "";
    }
    syncDeleteConfirmState();
    if (restoreFocus && deleteTriggerEl instanceof HTMLElement) {
      deleteTriggerEl.focus();
    }
    deleteTriggerEl = null;
  };

  const openDeleteModal = (payload) => {
    const tunnelId = String(payload?.tunnel_id || "").trim();
    if (!tunnelId || !deleteModalEl) return;

    const tunnelName = sanitizeUiText(payload?.tunnel_name, 96) || "(unnamed)";
    const route = sanitizeUiText(payload?.route, 96) || "unknown route";
    deleteTarget = {
      tunnel_id: tunnelId,
      tunnel_name: tunnelName,
      route,
    };

    if (deleteModalTitleEl) {
      deleteModalTitleEl.textContent = `Delete tunnel ${tunnelName}?`;
    }
    if (deleteModalImpactEl) {
      deleteModalImpactEl.textContent = `Impact: ${route}. Live connections will drop immediately.`;
    }
    if (deleteModalConfirmNameEl) {
      deleteModalConfirmNameEl.textContent = tunnelName;
    }
    if (deleteModalConfirmInputEl) {
      deleteModalConfirmInputEl.value = "";
    }
    deleteFlowInFlight = false;
    if (deleteModalConfirmEl) {
      deleteModalConfirmEl.textContent = "Delete tunnel";
    }
    syncDeleteConfirmState();
    deleteModalEl.hidden = false;
    syncBodyOverlayState();
    if (deleteModalConfirmInputEl) {
      deleteModalConfirmInputEl.focus();
    }
  };

  const performDeleteTunnel = async () => {
    if (!deleteTarget || deleteFlowInFlight || !deleteConfirmationMatches()) return;

    deleteFlowInFlight = true;
    if (deleteModalConfirmEl) {
      deleteModalConfirmEl.textContent = "Deleting...";
    }
    if (deleteModalCancelEl) {
      deleteModalCancelEl.disabled = true;
    }
    if (deleteModalCloseEl) {
      deleteModalCloseEl.disabled = true;
    }
    syncDeleteConfirmState();

    const headers = {
      "Idempotency-Key": generateIdempotencyKey(DELETE_IDEMPOTENCY_PREFIX),
    };
    if (sessionCsrfToken) {
      headers[UI_SESSION_CSRF_HEADER] = sessionCsrfToken;
    }

    try {
      const response = await fetch(
        `${TUNNELS_ROUTE}/${encodeURIComponent(deleteTarget.tunnel_id)}`,
        {
          method: "DELETE",
          credentials: "include",
          headers,
        }
      );
      if (!response.ok) {
        const error = await parseControlErrorResponse(response, "Delete tunnel failed");
        showErrorToast({
          ...error,
          dedupeKey: `delete-tunnel:${deleteTarget.tunnel_id}:${error.code}`,
        });
        return;
      }

      showSuccessToast(`Deleted tunnel ${deleteTarget.tunnel_name}`);
      deleteFlowInFlight = false;
      if (deleteModalCancelEl) {
        deleteModalCancelEl.disabled = false;
      }
      if (deleteModalCloseEl) {
        deleteModalCloseEl.disabled = false;
      }
      closeDeleteModal();
      await loadTunnels();
      return;
    } catch (_error) {
      showErrorToast({
        message: "Delete tunnel failed (network error)",
        code: "CONTROL_NETWORK_ERROR",
        help: "Check connectivity to the edge adapter and retry delete.",
        dedupeKey: `delete-tunnel:${deleteTarget.tunnel_id}:network`,
      });
    } finally {
      if (deleteModalOpen()) {
        deleteFlowInFlight = false;
        if (deleteModalConfirmEl) {
          deleteModalConfirmEl.textContent = "Delete tunnel";
        }
        if (deleteModalCancelEl) {
          deleteModalCancelEl.disabled = false;
        }
        if (deleteModalCloseEl) {
          deleteModalCloseEl.disabled = false;
        }
        syncDeleteConfirmState();
      }
    }
  };

  const normalizeFilterQuery = (value) =>
    String(value || "")
      .trim()
      .toLowerCase();

  const normalizeSortKey = (value) => {
    const sortKey = String(value || "").trim().toLowerCase();
    if (
      sortKey === "name-desc" ||
      sortKey === "protocol-asc" ||
      sortKey === "protocol-desc"
    ) {
      return sortKey;
    }
    return "name-asc";
  };

  const tunnelFilterText = (tunnel) =>
    [
      typeof tunnel.name === "string" ? tunnel.name : "",
      typeof tunnel.id === "string" ? tunnel.id : "",
      typeof tunnel.protocol === "string" ? tunnel.protocol : "",
      String(tunnel.destination_port ?? ""),
    ]
      .join(" ")
      .toLowerCase();

  const tunnelNameText = (tunnel) =>
    typeof tunnel.name === "string" && sanitizeUiText(tunnel.name, 96).length > 0
      ? sanitizeUiText(tunnel.name, 96)
      : "(unnamed)";

  const tunnelProtocolText = (tunnel) => {
    const protocol = sanitizeUiText(tunnel?.protocol, 12).toLowerCase();
    if (protocol === "http" || protocol === "tcp") {
      return protocol;
    }
    return "unknown";
  };

  const tunnelIdText = (tunnel) => sanitizeUiText(tunnel?.id, 128);

  const tunnelRouteText = (tunnel) => {
    const protocol = tunnelProtocolText(tunnel).toUpperCase();
    const destinationPort =
      Number.isInteger(tunnel.destination_port) && tunnel.destination_port > 0
        ? tunnel.destination_port
        : "N/A";
    return `${protocol} -> ${destinationPort}`;
  };

  const compactTunnelIdText = (tunnelId) => {
    if (tunnelId.length <= 14) return tunnelId;
    return `${tunnelId.slice(0, 5)}...${tunnelId.slice(-4)}`;
  };

  const statusForTunnel = (tunnel) => {
    const hasTunnelId = tunnelIdText(tunnel).length > 0;
    const hasRoute =
      Number.isInteger(tunnel.destination_port) && tunnel.destination_port > 0;
    if (hasTunnelId && hasRoute) {
      return { kind: "online", icon: "✓", label: "Online" };
    }
    return { kind: "error", icon: "⚠", label: "Error" };
  };

  const tunnelPublicUrl = (tunnel) => {
    const tunnelId = tunnelIdText(tunnel).toLowerCase();
    if (!tunnelId) return "";
    if (!/^[a-z0-9-]{3,63}$/.test(tunnelId)) return "";
    const protocol = tunnelProtocolText(tunnel).toLowerCase();
    if (protocol === "http") {
      return `https://${tunnelId}.${DEFAULT_PUBLIC_TUNNEL_DOMAIN}`;
    }
    if (protocol === "tcp") {
      return `tcp://${tunnelId}.${DEFAULT_PUBLIC_TUNNEL_DOMAIN}`;
    }
    return "";
  };

  const flashCopyButton = (button, success) => {
    if (!(button instanceof HTMLButtonElement)) return;
    const defaultLabel = button.dataset.defaultLabel || "Copy";
    button.textContent = success ? "Copied" : "Copy failed";
    window.setTimeout(() => {
      button.textContent = defaultLabel;
    }, 1100);
  };

  const compareText = (left, right) =>
    left.localeCompare(right, undefined, {
      numeric: true,
      sensitivity: "base",
    });

  const sortTunnels = (tunnels) => {
    const sorted = [...tunnels];
    sorted.sort((leftTunnel, rightTunnel) => {
      const leftName = tunnelNameText(leftTunnel);
      const rightName = tunnelNameText(rightTunnel);
      const leftProtocol = tunnelProtocolText(leftTunnel);
      const rightProtocol = tunnelProtocolText(rightTunnel);
      const compareByName = compareText(leftName, rightName);
      if (activeSortKey === "name-desc") {
        return compareText(rightName, leftName);
      }
      if (activeSortKey === "protocol-asc") {
        return compareText(leftProtocol, rightProtocol) || compareByName;
      }
      if (activeSortKey === "protocol-desc") {
        return compareText(rightProtocol, leftProtocol) || compareByName;
      }
      return compareByName;
    });
    return sorted;
  };

  const filteredTunnels = () => {
    if (!activeFilterQuery) return tunnelCache;
    return tunnelCache.filter((tunnel) =>
      tunnelFilterText(tunnel).includes(activeFilterQuery)
    );
  };

  const showTable = (show) => {
    if (!tunnelTableWrapEl) return;
    tunnelTableWrapEl.hidden = !show;
  };

  const showEmptyState = (show) => {
    if (!emptyStateEl) return;
    emptyStateEl.hidden = !show;
    if (!show) return;
    if (emptyStateTitleEl) {
      emptyStateTitleEl.textContent = "You have no active tunnels";
    }
    if (emptyStateDescriptionEl) {
      emptyStateDescriptionEl.textContent =
        "Open '+ Create Tunnel (CLI)' for commands, then refresh this page.";
    }
  };

  const renderTunnels = () => {
    const visibleTunnels = sortTunnels(filteredTunnels());

    const total = tunnelCache.length;
    const visible = visibleTunnels.length;
    setTunnelCount(total);
    if (total === 0) {
      showTable(false);
      showEmptyState(true);
      reconcileTunnelRows([]);
      setSummary("0 tunnels loaded");
      return;
    }

    showEmptyState(false);
    showTable(true);
    reconcileTunnelRows(visibleTunnels);

    if (activeFilterQuery) {
      setSummary(`${visible}/${total} tunnels shown`);
      return;
    }
    setSummary(`${total} tunnel${total === 1 ? "" : "s"} loaded`);
  };

  const clearSkeletonRows = () => {
    if (!tunnelRowsEl) return;
    const skeletonRows = tunnelRowsEl.querySelectorAll(".tunnel-row--skeleton");
    skeletonRows.forEach((row) => row.remove());
  };

  const createSkeletonCell = (widthClass) => {
    const cell = document.createElement("td");
    const bar = document.createElement("span");
    bar.className = `tunnel-skeleton ${widthClass}`;
    cell.appendChild(bar);
    return cell;
  };

  const showSkeletonRows = (count = 6) => {
    if (!tunnelRowsEl || !initialLoadPending) return;
    tunnelRowsEl.replaceChildren();
    for (let index = 0; index < count; index += 1) {
      const row = document.createElement("tr");
      row.className = "tunnel-row tunnel-row--skeleton";
      row.appendChild(createSkeletonCell("tunnel-skeleton--status"));
      row.appendChild(createSkeletonCell("tunnel-skeleton--name"));
      row.appendChild(createSkeletonCell("tunnel-skeleton--id"));
      row.appendChild(createSkeletonCell("tunnel-skeleton--route"));
      row.appendChild(createSkeletonCell("tunnel-skeleton--url"));
      row.appendChild(createSkeletonCell("tunnel-skeleton--actions"));
      tunnelRowsEl.appendChild(row);
    }
  };

  const tunnelSignature = (tunnel) =>
    JSON.stringify({
      id: tunnel.id,
      name: tunnel.name,
      protocol: tunnel.protocol,
      destination_port: tunnel.destination_port,
    });

  const upsertTunnelRow = (tunnel) => {
    const tunnelId = tunnelIdText(tunnel);
    if (!tunnelId || !tunnelRowsEl) return null;

    let row = tunnelRowsById.get(tunnelId);
    if (!row) {
      row = document.createElement("tr");
      row.className = "tunnel-row";
      row.setAttribute("data-tunnel-id", tunnelId);

      const statusCell = document.createElement("td");
      statusCell.className = "tunnel-row__status";
      const statusEl = document.createElement("span");
      statusEl.className = "tunnel-status";
      statusEl.setAttribute("role", "img");
      const statusIconEl = document.createElement("span");
      statusIconEl.className = "tunnel-status__icon";
      statusIconEl.setAttribute("aria-hidden", "true");
      const statusLabelEl = document.createElement("span");
      statusLabelEl.className = "tunnel-status__label";
      statusEl.appendChild(statusIconEl);
      statusEl.appendChild(statusLabelEl);
      statusCell.appendChild(statusEl);
      row.appendChild(statusCell);

      const nameEl = document.createElement("td");
      nameEl.className = "tunnel-row__name";
      row.appendChild(nameEl);

      const idCell = document.createElement("td");
      idCell.className = "tunnel-row__id-cell";
      const idWrap = document.createElement("div");
      idWrap.className = "tunnel-row__id-wrap";

      const idEl = document.createElement("code");
      idEl.className = "tunnel-row__id";
      idWrap.appendChild(idEl);
      const idCopyEl = document.createElement("button");
      idCopyEl.type = "button";
      idCopyEl.className = "copy-button copy-button--id";
      idCopyEl.dataset.defaultLabel = "Copy";
      idCopyEl.textContent = "Copy";
      idCopyEl.addEventListener("click", async () => {
        const copied = await copyText(row.dataset.tunnelIdValue || "");
        flashCopyButton(idCopyEl, copied);
      });
      idWrap.appendChild(idCopyEl);
      idCell.appendChild(idWrap);
      row.appendChild(idCell);

      const routeEl = document.createElement("td");
      routeEl.className = "tunnel-row__route";
      row.appendChild(routeEl);

      const urlCell = document.createElement("td");
      urlCell.className = "tunnel-row__url-cell";
      const urlWrap = document.createElement("div");
      urlWrap.className = "tunnel-row__url-wrap";
      const urlLinkEl = document.createElement("a");
      urlLinkEl.className = "tunnel-row__url-link";
      urlLinkEl.target = "_blank";
      urlLinkEl.rel = "noopener noreferrer";
      const urlCopyEl = document.createElement("button");
      urlCopyEl.type = "button";
      urlCopyEl.className = "copy-button copy-button--url";
      urlCopyEl.dataset.defaultLabel = "Copy";
      urlCopyEl.textContent = "Copy";
      urlCopyEl.addEventListener("click", async () => {
        const copied = await copyText(row.dataset.publicUrlValue || "");
        flashCopyButton(urlCopyEl, copied);
      });
      const urlEmptyEl = document.createElement("span");
      urlEmptyEl.className = "tunnel-row__url-empty";
      urlEmptyEl.textContent = "N/A";
      urlWrap.appendChild(urlLinkEl);
      urlWrap.appendChild(urlCopyEl);
      urlWrap.appendChild(urlEmptyEl);
      urlCell.appendChild(urlWrap);
      row.appendChild(urlCell);

      const actionsCell = document.createElement("td");
      actionsCell.className = "tunnel-row__actions";
      const deleteButtonEl = document.createElement("button");
      deleteButtonEl.type = "button";
      deleteButtonEl.className = "action-delete";
      deleteButtonEl.textContent = "Delete";
      deleteButtonEl.addEventListener("click", () => {
        window.dispatchEvent(
          new CustomEvent("edge-ui:delete-tunnel-requested", {
            detail: {
              tunnel_id: row.dataset.tunnelIdValue || "",
              tunnel_name: row.dataset.tunnelNameValue || "",
              route: row.dataset.routeValue || "",
            },
          })
        );
      });
      actionsCell.appendChild(deleteButtonEl);
      row.appendChild(actionsCell);

      tunnelRowsById.set(tunnelId, row);
    }

    const signature = tunnelSignature(tunnel);
    if (row.dataset.signature !== signature) {
      const statusCell = row.querySelector(".tunnel-row__status");
      const statusEl = row.querySelector(".tunnel-status");
      const statusIconEl = row.querySelector(".tunnel-status__icon");
      const statusLabelEl = row.querySelector(".tunnel-status__label");
      const nameEl = row.querySelector(".tunnel-row__name");
      const routeEl = row.querySelector(".tunnel-row__route");
      const idEl = row.querySelector(".tunnel-row__id");
      const idCopyEl = row.querySelector(".copy-button--id");
      const urlLinkEl = row.querySelector(".tunnel-row__url-link");
      const urlCopyEl = row.querySelector(".copy-button--url");
      const urlEmptyEl = row.querySelector(".tunnel-row__url-empty");
      const deleteButtonEl = row.querySelector(".action-delete");
      const tunnelName = tunnelNameText(tunnel);
      const route = tunnelRouteText(tunnel);
      const tunnelStatus = statusForTunnel(tunnel);
      const compactTunnelId = compactTunnelIdText(tunnelId);
      const publicUrl = tunnelPublicUrl(tunnel);
      row.dataset.tunnelIdValue = tunnelId;
      row.dataset.tunnelNameValue = tunnelName;
      row.dataset.routeValue = route;
      row.dataset.publicUrlValue = publicUrl;
      if (statusCell) {
        statusCell.setAttribute("aria-label", `Status ${tunnelStatus.label}`);
      }
      if (statusEl) {
        statusEl.className = `tunnel-status tunnel-status--${tunnelStatus.kind}`;
        statusEl.setAttribute("aria-label", `Status ${tunnelStatus.label}`);
      }
      if (statusIconEl) {
        statusIconEl.textContent = tunnelStatus.icon;
      }
      if (statusLabelEl) {
        statusLabelEl.textContent = tunnelStatus.label;
      }
      if (nameEl) {
        nameEl.textContent = tunnelName;
      }
      if (routeEl) {
        routeEl.textContent = route;
      }
      if (idEl) {
        idEl.textContent = compactTunnelId;
        idEl.title = tunnelId;
      }
      if (idCopyEl) {
        idCopyEl.setAttribute("aria-label", `Copy tunnel id ${tunnelId}`);
      }
      if (urlLinkEl) {
        if (publicUrl) {
          urlLinkEl.hidden = false;
          urlLinkEl.href = publicUrl;
          urlLinkEl.textContent = publicUrl;
        } else {
          urlLinkEl.hidden = true;
          urlLinkEl.removeAttribute("href");
          urlLinkEl.textContent = "";
        }
      }
      if (urlCopyEl) {
        urlCopyEl.hidden = !publicUrl;
        urlCopyEl.setAttribute(
          "aria-label",
          `Copy public URL for tunnel ${tunnelName}`
        );
      }
      if (urlEmptyEl) {
        urlEmptyEl.hidden = Boolean(publicUrl);
      }
      if (deleteButtonEl) {
        deleteButtonEl.setAttribute("aria-label", `Delete tunnel ${tunnelName}`);
      }
      row.dataset.signature = signature;
    }

    return row;
  };

  const reconcileTunnelRows = (tunnels) => {
    if (!tunnelRowsEl) return;
    clearSkeletonRows();
    const validTunnels = Array.isArray(tunnels)
      ? tunnels.filter(
          (tunnel) =>
            tunnel &&
            typeof tunnel === "object" &&
            typeof tunnel.id === "string" &&
            tunnel.id.length > 0
        )
      : [];

    const nextIds = new Set();
    validTunnels.forEach((tunnel, index) => {
      const row = upsertTunnelRow(tunnel);
      if (!row) return;

      nextIds.add(tunnel.id);
      const currentAtIndex = tunnelRowsEl.children.item(index);
      if (currentAtIndex !== row) {
        tunnelRowsEl.insertBefore(row, currentAtIndex || null);
      }
    });

    for (const [tunnelId, row] of tunnelRowsById.entries()) {
      if (nextIds.has(tunnelId)) continue;
      if (row.parentElement) {
        row.parentElement.removeChild(row);
      }
      tunnelRowsById.delete(tunnelId);
    }
  };

  const withManualRefreshDebounce = () => {
    if (!manualRefreshEl) return;
    manualRefreshEl.disabled = true;
    if (manualRefreshTimer) {
      clearTimeout(manualRefreshTimer);
    }
    manualRefreshTimer = setTimeout(() => {
      manualRefreshEl.disabled = false;
      manualRefreshTimer = null;
    }, MANUAL_REFRESH_DEBOUNCE_MS);
  };

  const loadSession = async () => {
    if (sessionLoadInFlight) return;
    sessionLoadInFlight = true;
    try {
      const response = await fetch(UI_SESSION_WHOAMI_ROUTE, {
        method: "GET",
        credentials: "include",
      });
      if (!response.ok) {
        sessionCsrfToken = "";
        sessionOwnerId = "";
        setSessionOwner("");
        setLogoutEnabled(false);
        setAuthenticatedState(false);
        return;
      }
      const payload = await response.json();
      const ownerId = payload?.owner_id;
      const csrfToken = payload?.csrf_token;
      sessionOwnerId = typeof ownerId === "string" ? ownerId : "";
      sessionCsrfToken = typeof csrfToken === "string" ? csrfToken : "";
      const authenticated = sessionOwnerId.length > 0 && sessionCsrfToken.length > 0;
      setSessionOwner(sessionOwnerId);
      setLogoutEnabled(authenticated);
      setAuthenticatedState(authenticated);
      if (authenticated) {
        setLoginError("");
      }
    } catch (_error) {
      sessionCsrfToken = "";
      sessionOwnerId = "";
      setSessionOwner("");
      setLogoutEnabled(false);
      setAuthenticatedState(false);
    } finally {
      sessionLoadInFlight = false;
    }
  };

  const loginSession = async () => {
    if (loginInFlight) return;
    const token = String(loginTokenInputEl?.value || "").trim();
    if (!token) {
      setLoginError("Bearer token is required.");
      return;
    }

    loginInFlight = true;
    setLoginPending(true);
    setLoginError("");
    try {
      const response = await fetch(UI_SESSION_LOGIN_ROUTE, {
        method: "POST",
        credentials: "include",
        headers: {
          Authorization: `Bearer ${token}`,
        },
      });
      if (!response.ok) {
        const error = await parseControlErrorResponse(response, "Login failed");
        setLoginError(error.message);
        return;
      }

      if (loginTokenInputEl) {
        loginTokenInputEl.value = "";
      }
      await loadSession();
      if (isAuthenticated) {
        await loadTunnels();
        startPolling();
        showSuccessToast(`Logged in as ${sessionOwnerId}`);
      } else {
        setLoginError("Login did not establish a valid UI session.");
      }
    } catch (_error) {
      setLoginError("Login failed (network error).");
    } finally {
      loginInFlight = false;
      setLoginPending(false);
    }
  };

  const logoutSession = async () => {
    if (logoutInFlight) return;
    logoutInFlight = true;
    setLogoutEnabled(false);
    try {
      const headers = {};
      if (sessionCsrfToken) {
        headers[UI_SESSION_CSRF_HEADER] = sessionCsrfToken;
      }
      const response = await fetch(UI_SESSION_LOGOUT_ROUTE, {
        method: "POST",
        credentials: "include",
        headers,
      });
      if (!response.ok) {
        const error = await parseControlErrorResponse(response, "Logout failed");
        showErrorToast({
          ...error,
          dedupeKey: `session-logout:${error.code}`,
        });
      } else {
        showSuccessToast("Logged out");
      }
    } catch (_error) {
      showErrorToast({
        message: "Logout failed (network error)",
        code: "CONTROL_NETWORK_ERROR",
        help: "Check network connectivity and retry logout.",
        dedupeKey: "session-logout:network",
      });
    } finally {
      sessionCsrfToken = "";
      sessionOwnerId = "";
      setSessionOwner("");
      await loadSession();
      await loadTunnels();
      logoutInFlight = false;
    }
  };

  const loadTunnels = async () => {
    if (!isAuthenticated) {
      stopPolling();
      tunnelCache = [];
      if (initialLoadPending) {
        initialLoadPending = false;
        clearSkeletonRows();
      }
      if (tunnelRowsEl) {
        tunnelRowsEl.replaceChildren();
      }
      tunnelRowsById.clear();
      setTunnelCount(0);
      return;
    }

    if (loadInFlight) return;
    loadInFlight = true;
    if (initialLoadPending) {
      setSummary("Loading tunnels...");
      showSkeletonRows();
    }
    try {
      const response = await fetch(TUNNELS_ROUTE, {
        method: "GET",
        credentials: "include",
      });
      if (response.status === 401) {
        await loadSession();
        tunnelCache = [];
        if (initialLoadPending) {
          initialLoadPending = false;
          clearSkeletonRows();
        }
        if (tunnelRowsEl) {
          tunnelRowsEl.replaceChildren();
        }
        tunnelRowsById.clear();
        setTunnelCount(0);
        return;
      }
      if (!response.ok) {
        const error = await parseControlErrorResponse(response, "Tunnel list unavailable");
        showErrorToast({
          ...error,
          dedupeKey: `tunnel-list:${error.code}`,
        });
        if (initialLoadPending) {
          initialLoadPending = false;
          clearSkeletonRows();
        }
        setSummary(error.message);
        return;
      }

      const payload = await response.json();
      tunnelCache = Array.isArray(payload.tunnels) ? payload.tunnels : [];
      if (initialLoadPending) {
        initialLoadPending = false;
        clearSkeletonRows();
      }
      renderTunnels();
      setLastUpdated(new Date());
    } catch (_error) {
      showErrorToast({
        message: "Tunnel list unavailable (network error)",
        code: "CONTROL_NETWORK_ERROR",
        help: "Check connectivity to the edge adapter and retry.",
        dedupeKey: "tunnel-list:network",
      });
      if (initialLoadPending) {
        initialLoadPending = false;
        clearSkeletonRows();
      }
      setSummary("Tunnel list unavailable (network error)");
    } finally {
      loadInFlight = false;
    }
  };

  const startPolling = () => {
    if (pollTimer || !isAuthenticated || !autoRefreshToggleEl || !autoRefreshToggleEl.checked) {
      return;
    }
    pollTimer = setInterval(() => {
      loadTunnels();
    }, POLL_INTERVAL_MS);
  };

  const stopPolling = () => {
    if (!pollTimer) return;
    clearInterval(pollTimer);
    pollTimer = null;
  };

  if (autoRefreshToggleEl) {
    setAutoRefreshState(autoRefreshToggleEl.checked);
    autoRefreshToggleEl.addEventListener("change", () => {
      if (autoRefreshToggleEl.checked) {
        startPolling();
      } else {
        stopPolling();
      }
      setAutoRefreshState(autoRefreshToggleEl.checked);
    });
  }

  if (manualRefreshEl) {
    manualRefreshEl.addEventListener("click", () => {
      withManualRefreshDebounce();
      loadTunnels();
    });
  }

  if (filterInputEl) {
    filterInputEl.addEventListener("input", () => {
      activeFilterQuery = normalizeFilterQuery(filterInputEl.value);
      renderTunnels();
    });
  }

  if (sortSelectEl) {
    activeSortKey = normalizeSortKey(sortSelectEl.value);
    sortSelectEl.addEventListener("change", () => {
      activeSortKey = normalizeSortKey(sortSelectEl.value);
      renderTunnels();
    });
  }

  if (emptyCreateTunnelEl) {
    emptyCreateTunnelEl.addEventListener("click", () => {
      if (!isAuthenticated) {
        setLoginError("Login required. Enter a bearer token to continue.");
        loginTokenInputEl?.focus();
        return;
      }
      window.dispatchEvent(new CustomEvent("edge-ui:create-tunnel-requested"));
    });
  }

  if (createTunnelButtonEl) {
    createTunnelButtonEl.addEventListener("click", () => {
      if (!isAuthenticated) {
        setLoginError("Login required. Enter a bearer token to continue.");
        loginTokenInputEl?.focus();
        return;
      }
      window.dispatchEvent(new CustomEvent("edge-ui:create-tunnel-requested"));
    });
  }

  if (loginFormEl) {
    loginFormEl.addEventListener("submit", (event) => {
      event.preventDefault();
      loginSession();
    });
  }

  if (loginTokenInputEl) {
    loginTokenInputEl.addEventListener("input", () => {
      if (!loginErrorEl?.hidden) {
        setLoginError("");
      }
    });
  }

  if (sessionLogoutEl) {
    sessionLogoutEl.addEventListener("click", () => {
      logoutSession();
    });
  }

  if (createNameInputEl) {
    createNameInputEl.addEventListener("blur", () => {
      createTouchedFields.name = true;
      renderCreateValidation();
    });
    createNameInputEl.addEventListener("input", () => {
      if (createTouchedFields.name) {
        renderCreateValidation();
      } else {
        syncCreateSubmitState();
      }
    });
  }

  if (createPortInputEl) {
    createPortInputEl.addEventListener("blur", () => {
      createTouchedFields.destination_port = true;
      renderCreateValidation();
    });
    createPortInputEl.addEventListener("input", () => {
      if (createTouchedFields.destination_port) {
        renderCreateValidation();
      } else {
        syncCreateSubmitState();
      }
    });
  }

  if (createTunnelIdInputEl) {
    createTunnelIdInputEl.addEventListener("blur", () => {
      createTouchedFields.tunnel_id = true;
      renderCreateValidation();
    });
    createTunnelIdInputEl.addEventListener("input", () => {
      if (createTouchedFields.tunnel_id) {
        renderCreateValidation();
      } else {
        syncCreateSubmitState();
      }
    });
  }

  if (createProtocolHttpEl) {
    createProtocolHttpEl.addEventListener("change", () => {
      syncCreateSubmitState();
    });
  }

  if (createProtocolTcpEl) {
    createProtocolTcpEl.addEventListener("change", () => {
      syncCreateSubmitState();
    });
  }

  if (createFormEl) {
    createFormEl.addEventListener("submit", (event) => {
      event.preventDefault();
      performCreateTunnel();
    });
  }

  if (createCancelEl) {
    createCancelEl.addEventListener("click", () => {
      closeCreateDrawer();
    });
  }

  if (createDrawerCloseEl) {
    createDrawerCloseEl.addEventListener("click", () => {
      closeCreateDrawer();
    });
  }

  if (createDrawerBackdropEl) {
    createDrawerBackdropEl.addEventListener("click", () => {
      closeCreateDrawer();
    });
  }

  if (deleteModalConfirmInputEl) {
    deleteModalConfirmInputEl.addEventListener("input", () => {
      syncDeleteConfirmState();
    });
    deleteModalConfirmInputEl.addEventListener("keydown", (event) => {
      if (event.key !== "Enter") return;
      event.preventDefault();
      performDeleteTunnel();
    });
  }

  if (deleteModalConfirmEl) {
    deleteModalConfirmEl.addEventListener("click", () => {
      performDeleteTunnel();
    });
  }

  if (deleteModalCancelEl) {
    deleteModalCancelEl.addEventListener("click", () => {
      closeDeleteModal();
    });
  }

  if (deleteModalCloseEl) {
    deleteModalCloseEl.addEventListener("click", () => {
      closeDeleteModal();
    });
  }

  if (deleteModalBackdropEl) {
    deleteModalBackdropEl.addEventListener("click", () => {
      closeDeleteModal();
    });
  }

  window.addEventListener("edge-ui:delete-tunnel-requested", (event) => {
    if (!isAuthenticated) {
      setLoginError("Login required. Enter a bearer token to continue.");
      loginTokenInputEl?.focus();
      return;
    }
    if (createDrawerOpen()) {
      closeCreateDrawer({ restoreFocus: false });
      if (createDrawerOpen()) return;
    }
    const detail = event?.detail;
    deleteTriggerEl = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    openDeleteModal(detail);
  });

  window.addEventListener("edge-ui:create-tunnel-requested", () => {
    if (!isAuthenticated) {
      setLoginError("Login required. Enter a bearer token to continue.");
      loginTokenInputEl?.focus();
      return;
    }
    createTriggerEl =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    openCreateDrawer();
  });

  window.addEventListener("keydown", (event) => {
    if (deleteModalOpen()) {
      if (trapFocusInContainer(deleteModalPanelEl, event)) return;
      if (event.key === "Escape") {
        closeDeleteModal();
      }
      return;
    }

    if (createDrawerOpen()) {
      if (trapFocusInContainer(createDrawerPanelEl, event)) return;
      if (event.key === "Escape") {
        closeCreateDrawer();
      }
    }
  });

  setSummary("");
  setSessionOwner("");
  setLogoutEnabled(false);
  setAuthenticatedState(false);
  setLoginPending(false);
  resetCreateForm();
  syncDeleteConfirmState();
  const initialize = async () => {
    await loadSession();
    await loadTunnels();
    startPolling();
  };
  void initialize();
}
