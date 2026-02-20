import { useMemo, useState } from "react";
import {
  QueryClient,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import {
  type ColumnDef,
  flexRender,
  getCoreRowModel,
  getSortedRowModel,
  type SortingState,
  useReactTable,
} from "@tanstack/react-table";
import { zodResolver } from "@hookform/resolvers/zod";
import { useForm } from "react-hook-form";
import { z } from "zod";

const TUNNELS_ROUTE = "/ui/api/tunnels";
const SESSION_LOGIN_ROUTE = "/ui/api/session/login";
const SESSION_LOGOUT_ROUTE = "/ui/api/session/logout";
const SESSION_WHOAMI_ROUTE = "/ui/api/session/whoami";
const CSRF_HEADER = "X-Grip-Csrf-Token";
const DEFAULT_PUBLIC_TUNNEL_DOMAIN = "shared.grip.test";
const ULID_PATTERN = /^[0-7][0-9A-HJKMNP-TV-Z]{25}$/i;

type SessionInfo = {
  api_version: string;
  owner_id: string;
  csrf_token: string;
};

type Tunnel = {
  id: string;
  name: string;
  protocol: string;
  destination_port: number;
};

type TunnelsResponse = {
  tunnels: Tunnel[];
};

const createTunnelSchema = z.object({
  name: z
    .string()
    .trim()
    .min(1, "Name is required.")
    .regex(/^[A-Za-z0-9-]+$/, "Use letters, numbers, or hyphens only."),
  protocol: z.enum(["http", "tcp"]),
  destination_port: z
    .string()
    .trim()
    .min(1, "Destination port is required.")
    .regex(/^\d+$/, "Destination port must be a whole number.")
    .refine((value) => {
      const port = Number.parseInt(value, 10);
      return Number.isInteger(port) && port >= 1 && port <= 65535;
    }, "Destination port must be between 1 and 65535."),
  tunnel_id: z
    .string()
    .trim()
    .optional()
    .refine((value) => !value || ULID_PATTERN.test(value), "Tunnel ID must be a valid ULID."),
});

type CreateTunnelForm = z.infer<typeof createTunnelSchema>;

const normalizedTunnelName = (value: string | null | undefined) => {
  const text = String(value ?? "").trim();
  return text.length > 0 ? text : "(unnamed)";
};

const tunnelPublicUrl = (tunnel: Tunnel): string => {
  const id = String(tunnel.id ?? "")
    .trim()
    .toLowerCase();
  if (!/^[a-z0-9-]{3,63}$/.test(id)) return "";
  if (tunnel.protocol === "http") {
    return `https://${id}.${DEFAULT_PUBLIC_TUNNEL_DOMAIN}`;
  }
  if (tunnel.protocol === "tcp") {
    return `tcp://${id}.${DEFAULT_PUBLIC_TUNNEL_DOMAIN}`;
  }
  return "";
};

const tunnelRoute = (tunnel: Tunnel): string => {
  const protocol = String(tunnel.protocol ?? "unknown").toUpperCase();
  const port = Number.isInteger(tunnel.destination_port) ? tunnel.destination_port : "N/A";
  return `${protocol} -> ${port}`;
};

const compactId = (id: string): string => {
  if (id.length <= 14) return id;
  return `${id.slice(0, 5)}...${id.slice(-4)}`;
};

const idempotencyKey = (prefix: string): string => {
  if (globalThis.crypto?.randomUUID) {
    return `${prefix}-${globalThis.crypto.randomUUID()}`;
  }
  return `${prefix}-${Date.now()}-${Math.floor(Math.random() * 1_000_000)}`;
};

const errorText = (error: unknown, fallback = "Unexpected error"): string => {
  if (error instanceof Error && error.message.trim()) return error.message.trim();
  return fallback;
};

const parseControlError = async (response: Response, fallbackMessage: string) => {
  const fallback = `${fallbackMessage} (${response.status})`;
  try {
    const payload = (await response.json()) as { error?: { message?: unknown } };
    const message = payload?.error?.message;
    if (typeof message === "string" && message.trim()) {
      return message.trim();
    }
  } catch (_error) {
    // Keep fallback when body is not JSON.
  }
  return fallback;
};

const copyText = async (value: string): Promise<boolean> => {
  const text = String(value ?? "").trim();
  if (!text) return false;
  if (window.isSecureContext && navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch (_error) {
      // Continue to fallback.
    }
  }

  const textarea = document.createElement("textarea");
  textarea.value = text;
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

const useSession = () =>
  useQuery({
    queryKey: ["ui", "session"],
    queryFn: async (): Promise<SessionInfo | null> => {
      const response = await fetch(SESSION_WHOAMI_ROUTE, {
        method: "GET",
        credentials: "include",
      });
      if (response.status === 401) return null;
      if (!response.ok) {
        const message = await parseControlError(response, "Session lookup failed");
        throw new Error(message);
      }
      return (await response.json()) as SessionInfo;
    },
  });

const useTunnels = (sessionReady: boolean, autoRefresh: boolean) =>
  useQuery({
    queryKey: ["ui", "tunnels"],
    enabled: sessionReady,
    refetchInterval: autoRefresh ? 5_000 : false,
    queryFn: async (): Promise<Tunnel[]> => {
      const response = await fetch(TUNNELS_ROUTE, {
        method: "GET",
        credentials: "include",
      });
      if (response.status === 401) return [];
      if (!response.ok) {
        const message = await parseControlError(response, "Tunnel list unavailable");
        throw new Error(message);
      }
      const payload = (await response.json()) as TunnelsResponse;
      return Array.isArray(payload.tunnels) ? payload.tunnels : [];
    },
  });

export function App() {
  const queryClient = useQueryClient();
  const [autoRefresh, setAutoRefresh] = useState(true);
  const [filterQuery, setFilterQuery] = useState("");
  const [sorting, setSorting] = useState<SortingState>([{ id: "name", desc: false }]);
  const [createOpen, setCreateOpen] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<Tunnel | null>(null);
  const [deleteConfirmInput, setDeleteConfirmInput] = useState("");
  const [notice, setNotice] = useState("");

  const sessionQuery = useSession();
  const session = sessionQuery.data;
  const tunnelsQuery = useTunnels(Boolean(session), autoRefresh);

  const loginForm = useForm<{ token: string }>({
    defaultValues: {
      token: "",
    },
  });

  const createForm = useForm<CreateTunnelForm>({
    resolver: zodResolver(createTunnelSchema),
    defaultValues: {
      name: "",
      protocol: "http",
      destination_port: "",
      tunnel_id: "",
    },
    mode: "onBlur",
  });

  const loginMutation = useMutation({
    mutationFn: async (token: string) => {
      const response = await fetch(SESSION_LOGIN_ROUTE, {
        method: "POST",
        credentials: "include",
        headers: {
          Authorization: `Bearer ${token.trim()}`,
        },
      });
      if (!response.ok) {
        const message = await parseControlError(response, "Login failed");
        throw new Error(message);
      }
      return (await response.json()) as SessionInfo;
    },
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ["ui", "session"] });
      await queryClient.invalidateQueries({ queryKey: ["ui", "tunnels"] });
      loginForm.reset();
      setNotice("Login succeeded.");
    },
  });

  const logoutMutation = useMutation({
    mutationFn: async () => {
      const headers: Record<string, string> = {};
      if (session?.csrf_token) {
        headers[CSRF_HEADER] = session.csrf_token;
      }
      const response = await fetch(SESSION_LOGOUT_ROUTE, {
        method: "POST",
        credentials: "include",
        headers,
      });
      if (!response.ok) {
        const message = await parseControlError(response, "Logout failed");
        throw new Error(message);
      }
    },
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ["ui", "session"] });
      await queryClient.invalidateQueries({ queryKey: ["ui", "tunnels"] });
      setNotice("Logged out.");
    },
  });

  const createMutation = useMutation({
    mutationFn: async (values: CreateTunnelForm) => {
      const parsed = createTunnelSchema.parse(values);
      const payload: {
        name: string;
        protocol: "http" | "tcp";
        destination_port: number;
        tunnel_id?: string;
      } = {
        name: parsed.name.toLowerCase(),
        protocol: parsed.protocol,
        destination_port: Number.parseInt(parsed.destination_port, 10),
      };
      if (parsed.tunnel_id) {
        payload.tunnel_id = parsed.tunnel_id.toLowerCase();
      }

      const headers: Record<string, string> = {
        "Content-Type": "application/json",
        "Idempotency-Key": idempotencyKey("ui-create"),
      };
      if (session?.csrf_token) {
        headers[CSRF_HEADER] = session.csrf_token;
      }

      const response = await fetch(TUNNELS_ROUTE, {
        method: "POST",
        credentials: "include",
        headers,
        body: JSON.stringify(payload),
      });
      if (!response.ok) {
        const message = await parseControlError(response, "Create tunnel failed");
        throw new Error(message);
      }
    },
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ["ui", "tunnels"] });
      createForm.reset();
      setCreateOpen(false);
      setNotice("Tunnel created.");
    },
  });

  const deleteMutation = useMutation({
    mutationFn: async (tunnel: Tunnel) => {
      const headers: Record<string, string> = {
        "Idempotency-Key": idempotencyKey("ui-delete"),
      };
      if (session?.csrf_token) {
        headers[CSRF_HEADER] = session.csrf_token;
      }

      const response = await fetch(`${TUNNELS_ROUTE}/${encodeURIComponent(tunnel.id)}`, {
        method: "DELETE",
        credentials: "include",
        headers,
      });
      if (!response.ok) {
        const message = await parseControlError(response, "Delete tunnel failed");
        throw new Error(message);
      }
    },
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ["ui", "tunnels"] });
      setDeleteTarget(null);
      setDeleteConfirmInput("");
      setNotice("Tunnel deleted.");
    },
  });

  const allTunnels = tunnelsQuery.data ?? [];
  const filteredTunnels = useMemo(() => {
    const query = filterQuery.trim().toLowerCase();
    if (!query) return allTunnels;
    return allTunnels.filter((tunnel) =>
      [tunnel.id, tunnel.name, tunnel.protocol, String(tunnel.destination_port)]
        .join(" ")
        .toLowerCase()
        .includes(query)
    );
  }, [allTunnels, filterQuery]);

  const columns: ColumnDef<Tunnel>[] = [
    {
      id: "status",
      header: "Status",
      cell: ({ row }) => {
        const tunnel = row.original;
        const online = tunnel.id.length > 0 && Number.isInteger(tunnel.destination_port);
        return (
          <span className={`status status--${online ? "online" : "error"}`}>
            <span aria-hidden="true">{online ? "✓" : "!"}</span>
            <span>{online ? "Online" : "Error"}</span>
          </span>
        );
      },
    },
    {
      accessorKey: "name",
      header: "Name",
      cell: ({ row }) => <strong>{normalizedTunnelName(row.original.name)}</strong>,
    },
    {
      accessorKey: "id",
      header: "ID",
      cell: ({ row }) => {
        const tunnelId = row.original.id;
        return (
          <span className="mono">
            {compactId(tunnelId)}
            <button
              type="button"
              className="inline-button"
              onClick={async () => {
                const copied = await copyText(tunnelId);
                setNotice(copied ? "Tunnel ID copied." : "Tunnel ID copy failed.");
              }}
            >
              Copy
            </button>
          </span>
        );
      },
    },
    {
      id: "route",
      accessorFn: (row) => `${row.protocol}:${row.destination_port}`,
      header: "Protocol + Port",
      cell: ({ row }) => tunnelRoute(row.original),
    },
    {
      id: "public_url",
      accessorFn: (row) => tunnelPublicUrl(row),
      header: "Public URL",
      cell: ({ row }) => {
        const publicUrl = tunnelPublicUrl(row.original);
        if (!publicUrl) return <span>N/A</span>;
        return (
          <span className="url-cell">
            <a href={publicUrl} target="_blank" rel="noreferrer">
              {publicUrl}
            </a>
            <button
              type="button"
              className="inline-button"
              onClick={async () => {
                const copied = await copyText(publicUrl);
                setNotice(copied ? "Public URL copied." : "Public URL copy failed.");
              }}
            >
              Copy
            </button>
          </span>
        );
      },
    },
    {
      id: "actions",
      header: "Actions",
      cell: ({ row }) => (
        <button
          type="button"
          className="danger-button"
          onClick={() => {
            setDeleteTarget(row.original);
            setDeleteConfirmInput("");
          }}
        >
          Delete
        </button>
      ),
    },
  ];

  const table = useReactTable({
    data: filteredTunnels,
    columns,
    state: { sorting },
    onSortingChange: setSorting,
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
  });

  const deleteTargetName = deleteTarget ? normalizedTunnelName(deleteTarget.name) : "";
  const deleteConfirmed = deleteTarget !== null && deleteConfirmInput === deleteTargetName;

  return (
    <div className="app-shell">
      <header className="topbar">
        <h1>Edge UI</h1>
        <div className="topbar-actions">
          <label>
            <input
              type="checkbox"
              checked={autoRefresh}
              onChange={(event) => setAutoRefresh(event.target.checked)}
            />
            Auto-refresh
          </label>
          <button type="button" onClick={() => void tunnelsQuery.refetch()}>
            Refresh
          </button>
          {session ? (
            <>
              <span>User: {session.owner_id}</span>
              <button type="button" onClick={() => logoutMutation.mutate()}>
                Logout
              </button>
            </>
          ) : null}
        </div>
      </header>

      {notice ? <p className="notice">{notice}</p> : null}

      {sessionQuery.isLoading ? <p>Loading session...</p> : null}

      {!session ? (
        <section className="card">
          <h2>Login</h2>
          <form
            onSubmit={loginForm.handleSubmit((values) => {
              loginMutation.mutate(values.token);
            })}
          >
            <label htmlFor="token">Bearer Token</label>
            <input id="token" type="password" autoComplete="off" {...loginForm.register("token")} />
            <button type="submit" disabled={loginMutation.isPending}>
              Login
            </button>
          </form>
          {sessionQuery.error ? <p>{errorText(sessionQuery.error, "Session check failed.")}</p> : null}
          {loginMutation.error ? <p>{errorText(loginMutation.error, "Login failed.")}</p> : null}
        </section>
      ) : (
        <>
          <div className="page-header">
            <h2>Tunnels ({allTunnels.length})</h2>
            <button type="button" onClick={() => setCreateOpen(true)}>
              + Create Tunnel
            </button>
          </div>

          <div className="controls">
            <input
              type="search"
              placeholder="Filter by name, id, protocol, port"
              value={filterQuery}
              onChange={(event) => setFilterQuery(event.target.value)}
            />
          </div>

          {tunnelsQuery.error ? <p>{errorText(tunnelsQuery.error, "Tunnel list unavailable.")}</p> : null}

          <div className="table-wrap">
            <table>
              <thead>
                {table.getHeaderGroups().map((headerGroup) => (
                  <tr key={headerGroup.id}>
                    {headerGroup.headers.map((header) => {
                      const canSort = header.column.getCanSort();
                      const sortState = header.column.getIsSorted();
                      return (
                        <th key={header.id}>
                          {canSort ? (
                            <button
                              type="button"
                              className="sort-button"
                              onClick={header.column.getToggleSortingHandler()}
                            >
                              {flexRender(header.column.columnDef.header, header.getContext())}
                              {sortState === "asc" ? " ↑" : ""}
                              {sortState === "desc" ? " ↓" : ""}
                            </button>
                          ) : (
                            flexRender(header.column.columnDef.header, header.getContext())
                          )}
                        </th>
                      );
                    })}
                  </tr>
                ))}
              </thead>
              <tbody>
                {table.getRowModel().rows.length === 0 ? (
                  <tr>
                    <td colSpan={6}>No tunnels found.</td>
                  </tr>
                ) : (
                  table.getRowModel().rows.map((row) => (
                    <tr key={row.id}>
                      {row.getVisibleCells().map((cell) => (
                        <td key={cell.id}>
                          {flexRender(cell.column.columnDef.cell, cell.getContext())}
                        </td>
                      ))}
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </>
      )}

      {createOpen ? (
        <section className="overlay">
          <div className="panel">
            <h3>Create tunnel</h3>
            <form
              onSubmit={createForm.handleSubmit((values) => {
                createMutation.mutate(values);
              })}
            >
              <label htmlFor="create-name">Name</label>
              <input id="create-name" {...createForm.register("name")} />
              <p className="error-text">{createForm.formState.errors.name?.message}</p>

              <label htmlFor="create-protocol">Protocol</label>
              <select id="create-protocol" {...createForm.register("protocol")}>
                <option value="http">HTTP</option>
                <option value="tcp">TCP</option>
              </select>

              <label htmlFor="create-port">Destination port</label>
              <input id="create-port" inputMode="numeric" {...createForm.register("destination_port")} />
              <p className="error-text">{createForm.formState.errors.destination_port?.message}</p>

              <label htmlFor="create-tunnel-id">Tunnel ID (optional)</label>
              <input id="create-tunnel-id" {...createForm.register("tunnel_id")} />
              <p className="error-text">{createForm.formState.errors.tunnel_id?.message}</p>

              <div className="panel-actions">
                <button
                  type="button"
                  onClick={() => {
                    setCreateOpen(false);
                    createForm.reset();
                  }}
                >
                  Cancel
                </button>
                <button type="submit" disabled={createMutation.isPending}>
                  Create Tunnel
                </button>
              </div>
            </form>
            {createMutation.error ? <p>{errorText(createMutation.error, "Create failed.")}</p> : null}
          </div>
        </section>
      ) : null}

      {deleteTarget ? (
        <section className="overlay">
          <div className="panel panel-danger">
            <h3>Delete tunnel {deleteTargetName}?</h3>
            <p>This action cannot be undone. Active connections will be dropped immediately.</p>
            <p>Impact: {tunnelRoute(deleteTarget)}</p>
            <label htmlFor="delete-confirm-input">
              Type <code>{deleteTargetName}</code> to confirm.
            </label>
            <input
              id="delete-confirm-input"
              value={deleteConfirmInput}
              onChange={(event) => setDeleteConfirmInput(event.target.value)}
            />
            <div className="panel-actions">
              <button
                type="button"
                onClick={() => {
                  setDeleteTarget(null);
                  setDeleteConfirmInput("");
                }}
              >
                Cancel
              </button>
              <button
                type="button"
                className="danger-button"
                disabled={!deleteConfirmed || deleteMutation.isPending}
                onClick={() => {
                  if (!deleteTarget) return;
                  deleteMutation.mutate(deleteTarget);
                }}
              >
                Delete tunnel
              </button>
            </div>
            {deleteMutation.error ? <p>{errorText(deleteMutation.error, "Delete failed.")}</p> : null}
          </div>
        </section>
      ) : null}
    </div>
  );
}

export const buildQueryClientForTests = () =>
  new QueryClient({
    defaultOptions: {
      queries: {
        retry: false,
      },
    },
  });
