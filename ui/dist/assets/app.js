const EDGE_UI_SHELL_MARKER = "Edge UI shell loaded";
const TUNNELS_ROUTE = "/ui/api/tunnels";
const POLL_INTERVAL_MS = 5000;
const MANUAL_REFRESH_DEBOUNCE_MS = 900;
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
        <div class="shell__header-right">
          <div class="shell__controls">
            <label class="shell__toggle">
              <input id="auto-refresh-toggle" type="checkbox" checked />
              Auto-refresh
            </label>
            <button id="manual-refresh" type="button">Refresh</button>
          </div>
          <p class="shell__updated">
            Last updated:
            <time id="last-updated" datetime="">Never</time>
          </p>
        </div>
      </header>
      <main>
        <div class="page-header">
          <div class="page-header__title-wrap">
            <h2 class="page-header__title">Tunnels</h2>
            <span id="tunnel-count-badge" class="page-header__count">0</span>
          </div>
          <button id="create-tunnel-button" type="button" class="page-header__create">
            + Create Tunnel
          </button>
        </div>
        <p id="tunnel-summary" class="shell__summary">Loading tunnels...</p>
        <div class="shell__list-controls">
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
            Create your first tunnel to start routing traffic through this edge.
          </p>
          <div class="empty-state__actions">
            <button id="empty-create-tunnel" type="button">Create your first tunnel</button>
            <a href="${TUNNELING_GUIDE_URL}" target="_blank" rel="noopener noreferrer">
              Read the tunneling guide
            </a>
          </div>
        </section>
      </main>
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
  const manualRefreshEl = document.getElementById("manual-refresh");
  const tunnelRowsById = new Map();
  let tunnelCache = [];
  let activeFilterQuery = "";
  let activeSortKey = "name-asc";
  let pollTimer = null;
  let loadInFlight = false;
  let manualRefreshTimer = null;
  let initialLoadPending = true;

  const setLastUpdated = (timestamp) => {
    if (!lastUpdatedEl) return;
    const iso = timestamp.toISOString();
    lastUpdatedEl.setAttribute("datetime", iso);
    lastUpdatedEl.textContent = timestamp.toLocaleString();
  };

  const setSummary = (text) => {
    if (!summaryEl) return;
    summaryEl.textContent = text;
  };

  const setTunnelCount = (count) => {
    if (!tunnelCountBadgeEl) return;
    tunnelCountBadgeEl.textContent = String(count);
    tunnelCountBadgeEl.setAttribute("aria-label", `${count} tunnels total`);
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
    typeof tunnel.name === "string" && tunnel.name.trim().length > 0
      ? tunnel.name.trim()
      : "(unnamed)";

  const tunnelProtocolText = (tunnel) =>
    typeof tunnel.protocol === "string" && tunnel.protocol.trim().length > 0
      ? tunnel.protocol.trim()
      : "unknown";

  const tunnelIdText = (tunnel) =>
    typeof tunnel.id === "string" ? tunnel.id.trim() : "";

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
    return { kind: "error", icon: "!", label: "Error" };
  };

  const tunnelPublicUrl = (tunnel) => {
    const tunnelId = tunnelIdText(tunnel);
    if (!tunnelId) return "";
    const protocol = tunnelProtocolText(tunnel).toLowerCase();
    if (protocol === "http") {
      return `https://${tunnelId}.${DEFAULT_PUBLIC_TUNNEL_DOMAIN}`;
    }
    if (protocol === "tcp") {
      return `tcp://${tunnelId}.${DEFAULT_PUBLIC_TUNNEL_DOMAIN}`;
    }
    return "";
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
      emptyStateTitleEl.textContent = "No tunnels configured";
    }
    if (emptyStateDescriptionEl) {
      emptyStateDescriptionEl.textContent =
        "Create your first tunnel to start routing traffic through this edge.";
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

  const loadTunnels = async () => {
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
      if (!response.ok) {
        if (initialLoadPending) {
          initialLoadPending = false;
          clearSkeletonRows();
        }
        setSummary(`Tunnel list unavailable (${response.status})`);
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
    if (pollTimer || !autoRefreshToggleEl || !autoRefreshToggleEl.checked) return;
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
    autoRefreshToggleEl.addEventListener("change", () => {
      if (autoRefreshToggleEl.checked) {
        startPolling();
      } else {
        stopPolling();
      }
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
      window.dispatchEvent(new CustomEvent("edge-ui:create-tunnel-requested"));
    });
  }

  if (createTunnelButtonEl) {
    createTunnelButtonEl.addEventListener("click", () => {
      window.dispatchEvent(new CustomEvent("edge-ui:create-tunnel-requested"));
    });
  }

  setSummary(EDGE_UI_SHELL_MARKER);
  loadTunnels();
  startPolling();
}
