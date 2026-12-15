import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { WebglAddon } from "@xterm/addon-webgl";
import "@xterm/xterm/css/xterm.css";

const JOIN_ROUTE = (shareId: string) => `/v1/ssh-shares/${shareId}/join`;
const INFO_ROUTE = (shareId: string) => `/v1/ssh-shares/${shareId}`;
const CONNECT_ROUTE = (shareId: string) => `/v1/ssh-shares/${shareId}/connect`;
const SESSION_KEY_PREFIX = "grip.ssh.key.";
const FRAME_VERSION = 1;
const FRAME_TERMINAL = 0x01;
const FRAME_RESIZE = 0x02;
const FRAME_CONTROL = 0x03;
const FRAME_PING = 0x04;
const FRAME_CREDIT = 0x05;
const FRAME_REPLAY = 0x06;
const HEADER_LENGTH = 11;
const INITIAL_CREDIT_BYTES = 256 * 1024;
const CREDIT_ACK_THRESHOLD = 64 * 1024;
const TERMINAL_THEME = {
  background: "#0b1020",
  foreground: "#e5e7eb",
  cursor: "#60a5fa",
  black: "#1e1e1e",
  red: "#f44747",
  green: "#23d18b",
  yellow: "#f5f543",
  blue: "#3b8eea",
  magenta: "#d670d6",
  cyan: "#29b8db",
  white: "#e5e5e5",
  brightBlack: "#808080",
  brightRed: "#ff6b68",
  brightGreen: "#4be38a",
  brightYellow: "#ffff66",
  brightBlue: "#6aaeff",
  brightMagenta: "#e98be9",
  brightCyan: "#5edcf4",
  brightWhite: "#ffffff",
};

type JoinResult = {
  participant_id: string;
  state: "connected" | "pending_approval";
  read_only: boolean;
  expires_at_unix: number;
};
type ShareInfo = { expires_at_unix: number; read_only: boolean; require_approval: boolean };

function decodeBase64Url(value: string): Uint8Array {
  const normalized = value.replace(/-/g, "+").replace(/_/g, "/");
  const padded = normalized + "=".repeat((4 - (normalized.length % 4)) % 4);
  const binary = atob(padded);
  return Uint8Array.from(binary, (character) => character.charCodeAt(0));
}

function decodeHex(value: string): Uint8Array {
  if (value.length % 2 !== 0 || !/^[0-9a-f]+$/i.test(value)) {
    throw new Error("The share key is malformed.");
  }
  const bytes = new Uint8Array(value.length / 2);
  for (let index = 0; index < bytes.length; index += 1) {
    bytes[index] = Number.parseInt(value.slice(index * 2, index * 2 + 2), 16);
  }
  return bytes;
}

function encodeFrameSequence(sequence: bigint): Uint8Array {
  const result = new Uint8Array(8);
  new DataView(result.buffer).setBigUint64(0, sequence, false);
  return result;
}

function makeNonce(direction: number, sequence: bigint): Uint8Array {
  const nonce = new Uint8Array(12);
  nonce[3] = direction;
  nonce.set(encodeFrameSequence(sequence), 4);
  return nonce;
}

function makeAdditionalData(shareId: string, header: Uint8Array, sequenceBytes: Uint8Array) {
  const shareBytes = new TextEncoder().encode(shareId);
  const data = new Uint8Array(shareBytes.length + header.length + sequenceBytes.length);
  data.set(shareBytes, 0);
  data.set(header, shareBytes.length);
  data.set(sequenceBytes, shareBytes.length + header.length);
  return data;
}

async function importSessionKey(raw: Uint8Array): Promise<CryptoKey> {
  if (raw.length !== 32) throw new Error("The share key is invalid.");
  return crypto.subtle.importKey("raw", raw, "AES-GCM", false, ["encrypt", "decrypt"]);
}

function persistSequence(primaryKey: string, fallbackKey: string, value: string) {
  try {
    localStorage.setItem(primaryKey, value);
  } catch {
    try {
      sessionStorage.setItem(fallbackKey, value);
    } catch {
      // Keep the in-memory counter for this connection if storage is blocked.
    }
  }
}

export function SshShare({ shareId }: { shareId: string }) {
  const terminalHost = useRef<HTMLDivElement | null>(null);
  const terminalRef = useRef<Terminal | null>(null);
  const socketRef = useRef<WebSocket | null>(null);
  const sendSequence = useRef(0n);
  const receiveSequence = useRef(0n);
  const incomingFrames = useRef<Promise<void>>(Promise.resolve());
  const sessionKey = useRef<CryptoKey | null>(null);
  const [joinToken, setJoinToken] = useState<string | null>(null);
  const [joinResult, setJoinResult] = useState<JoinResult | null>(null);
  const [status, setStatus] = useState("Review the session notice before joining.");
  const [noticeAccepted, setNoticeAccepted] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [ownerHasControl, setOwnerHasControl] = useState(false);
  const [targetExited, setTargetExited] = useState(false);
  const [targetRestarting, setTargetRestarting] = useState(false);
  const [latencyMs, setLatencyMs] = useState<number | null>(null);
  const [keyboardOpen, setKeyboardOpen] = useState(false);
  const [ctrlSticky, setCtrlSticky] = useState(false);
  const [altSticky, setAltSticky] = useState(false);
  const [wideColumns, setWideColumns] = useState<number | null>(null);
  const [fontSize, setFontSize] = useState(12);
  const targetExitedRef = useRef(false);
  const targetRestartingRef = useRef(false);
  const ctrlStickyRef = useRef(false);
  const altStickyRef = useRef(false);
  const wideColumnsRef = useRef<number | null>(null);
  const fitRef = useRef<FitAddon | null>(null);
  const [remainingSeconds, setRemainingSeconds] = useState<number | null>(null);
  const [shareInfo, setShareInfo] = useState<ShareInfo | null>(null);
  const pendingCredit = useRef(0);
  const outgoingFrames = useRef<Promise<void>>(Promise.resolve());
  const replaying = useRef(false);

  const keyStorageId = useMemo(() => `${SESSION_KEY_PREFIX}${shareId}`, [shareId]);
  const legacySendSequenceId = useMemo(() => `${SESSION_KEY_PREFIX}${shareId}.send`, [shareId]);
  const legacyReceiveSequenceId = useMemo(() => `${SESSION_KEY_PREFIX}${shareId}.receive`, [shareId]);
  const activeSendSequenceId = useRef(legacySendSequenceId);
  const activeReceiveSequenceId = useRef(legacyReceiveSequenceId);

  useEffect(() => {
    const visualViewport = window.visualViewport;
    const initialHeight = window.innerHeight;
    const updateViewport = () => {
      const visibleHeight = visualViewport?.height ?? window.innerHeight;
      const offsetTop = visualViewport?.offsetTop ?? 0;
      document.documentElement.style.setProperty(
        "--grip-ssh-viewport-height",
        `${Math.round(visibleHeight + offsetTop)}px`,
      );
      const keyboardVisible =
        window.innerWidth <= 640 &&
        initialHeight - (visibleHeight + offsetTop) > 140;
      setKeyboardOpen(keyboardVisible);
    };
    const onFocus = () => window.requestAnimationFrame(updateViewport);
    updateViewport();
    window.addEventListener("resize", updateViewport);
    visualViewport?.addEventListener("resize", updateViewport);
    visualViewport?.addEventListener("scroll", updateViewport);
    terminalHost.current?.addEventListener("focusin", onFocus);
    terminalHost.current?.addEventListener("focusout", onFocus);
    return () => {
      window.removeEventListener("resize", updateViewport);
      visualViewport?.removeEventListener("resize", updateViewport);
      visualViewport?.removeEventListener("scroll", updateViewport);
      terminalHost.current?.removeEventListener("focusin", onFocus);
      terminalHost.current?.removeEventListener("focusout", onFocus);
      document.documentElement.style.removeProperty("--grip-ssh-viewport-height");
    };
  }, []);

  useEffect(() => {
    const params = new URLSearchParams(window.location.hash.slice(1));
    const fragmentJoinToken = params.get("join");
    const fragmentKey = params.get("k");
    if (fragmentJoinToken) setJoinToken(fragmentJoinToken);

    if (fragmentKey) {
      try {
        sessionStorage.setItem(keyStorageId, fragmentKey);
      } catch {
        setError("This browser could not store the session key for refresh recovery.");
      }
    }

    const storedSendSequence = sessionStorage.getItem(legacySendSequenceId);
    const storedReceiveSequence = sessionStorage.getItem(legacyReceiveSequenceId);
    if (storedSendSequence && /^\d+$/.test(storedSendSequence)) {
      sendSequence.current = BigInt(storedSendSequence);
    }
    if (storedReceiveSequence && /^\d+$/.test(storedReceiveSequence)) {
      receiveSequence.current = BigInt(storedReceiveSequence);
    }

    if (window.location.hash) {
      window.history.replaceState(null, "", `${window.location.pathname}${window.location.search}`);
    }

    const storedKey = sessionStorage.getItem(keyStorageId);
    if (storedKey) {
      try {
        const keyBytes = /^[0-9a-f]{64}$/i.test(storedKey)
          ? decodeHex(storedKey)
          : decodeBase64Url(storedKey);
        void importSessionKey(keyBytes)
          .then((key) => {
            sessionKey.current = key;
          })
          .catch((cause: unknown) => setError(cause instanceof Error ? cause.message : "Invalid session key."));
      } catch (cause) {
        setError(cause instanceof Error ? cause.message : "Invalid session key.");
      }
    }

    return () => {
      socketRef.current?.close(1000, "page closed");
      socketRef.current = null;
    };
  }, [keyStorageId, legacyReceiveSequenceId, legacySendSequenceId]);

  useEffect(() => {
    let active = true;
    void fetch(INFO_ROUTE(shareId), { credentials: "omit", cache: "no-store" })
      .then(async (response) => response.ok ? await response.json() as ShareInfo : null)
      .then((info) => { if (active && info) setShareInfo(info); })
      .catch(() => { if (active) setError("Could not load this share’s access details."); });
    return () => { active = false; };
  }, [shareId]);

  const loadJoinStatus = useCallback(async () => {
    const response = await fetch(JOIN_ROUTE(shareId), { credentials: "include" });
    if (!response.ok) return null;
    return (await response.json()) as JoinResult;
  }, [shareId]);

  const bindParticipantSequences = useCallback((participantId: string) => {
    const sendId = `${SESSION_KEY_PREFIX}${shareId}.${participantId}.send`;
    const receiveId = `${SESSION_KEY_PREFIX}${shareId}.${participantId}.receive`;
    let storedSend: string | null = null;
    let storedReceive: string | null = null;
    try {
      storedSend = localStorage.getItem(sendId);
      storedReceive = localStorage.getItem(receiveId);
    } catch {
      // Fall back to tab-scoped counters if persistent browser storage is blocked.
    }
    storedSend ??= sessionStorage.getItem(legacySendSequenceId);
    storedReceive ??= sessionStorage.getItem(legacyReceiveSequenceId);
    sendSequence.current = storedSend && /^\d+$/.test(storedSend) ? BigInt(storedSend) : 0n;
    receiveSequence.current = storedReceive && /^\d+$/.test(storedReceive) ? BigInt(storedReceive) : 0n;
    activeSendSequenceId.current = sendId;
    activeReceiveSequenceId.current = receiveId;
  }, [legacyReceiveSequenceId, legacySendSequenceId, shareId]);

  const join = useCallback(async () => {
    setError("");
    setBusy(true);
    try {
      if (!sessionKey.current) {
        const storedKey = sessionStorage.getItem(keyStorageId);
        if (!storedKey) throw new Error("This share link is missing its session key. Ask the owner for a fresh link.");
        const keyBytes = /^[0-9a-f]{64}$/i.test(storedKey) ? decodeHex(storedKey) : decodeBase64Url(storedKey);
        sessionKey.current = await importSessionKey(keyBytes);
      }

      let result: JoinResult | null = null;
      if (joinToken) {
        const response = await fetch(JOIN_ROUTE(shareId), {
          method: "POST",
          credentials: "include",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ join_token: joinToken }),
        });
        if (!response.ok) {
          const payload = await response.json().catch(() => null);
          // The one-use invite token may already have been redeemed by this
          // participant. Reuse the HttpOnly cookie when the same link is
          // reopened after closing or refreshing the page.
          result = await loadJoinStatus();
          if (!result) {
            throw new Error(payload?.error?.message ?? `Could not join share (${response.status}).`);
          }
        } else {
          result = (await response.json()) as JoinResult;
        }
        setJoinToken(null);
      } else {
        result = await loadJoinStatus();
        if (!result) throw new Error("No active browser session was found. Reopen your share link.");
      }
      bindParticipantSequences(result.participant_id);
      setJoinResult(result);
      setStatus(result.state === "connected" ? "Connected" : "Waiting for the owner to approve you…");
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Could not join this share.");
    } finally {
      setBusy(false);
    }
  }, [bindParticipantSequences, joinToken, keyStorageId, loadJoinStatus, shareId]);

  useEffect(() => {
    if (joinResult?.state !== "pending_approval") return;
    let active = true;
    const timer = window.setInterval(() => {
      void loadJoinStatus().then((result) => {
        if (active && result?.state === "connected") {
          setJoinResult(result);
          setStatus("Connected");
        }
      });
    }, 1_500);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [joinResult?.state, loadJoinStatus]);

  useEffect(() => {
    const expiresAt = joinResult?.expires_at_unix ?? shareInfo?.expires_at_unix;
    if (!expiresAt) return;
    const update = () => setRemainingSeconds(Math.max(0, expiresAt - Math.floor(Date.now() / 1000)));
    update();
    const timer = window.setInterval(update, 1_000);
    return () => window.clearInterval(timer);
  }, [joinResult?.expires_at_unix, shareInfo?.expires_at_unix]);

  const encryptFrame = useCallback(async (frameType: number, payload: Uint8Array) => {
    const key = sessionKey.current;
    if (!key) throw new Error("The session key is not available.");
    const sequence = sendSequence.current;
    sendSequence.current += 1n;
    persistSequence(
      activeSendSequenceId.current,
      legacySendSequenceId,
      sendSequence.current.toString(),
    );
    const sequenceBytes = encodeFrameSequence(sequence);
    const header = new Uint8Array([FRAME_VERSION, 0, frameType]);
    const ciphertext = await crypto.subtle.encrypt(
      {
        name: "AES-GCM",
        iv: makeNonce(0, sequence),
        additionalData: makeAdditionalData(shareId, header, sequenceBytes),
      },
      key,
      payload,
    );
    const result = new Uint8Array(HEADER_LENGTH + ciphertext.byteLength);
    result.set(header, 0);
    result.set(sequenceBytes, 3);
    result.set(new Uint8Array(ciphertext), HEADER_LENGTH);
    return result;
  }, [legacySendSequenceId, shareId]);

  const sendEncryptedFrame = useCallback((socket: WebSocket, frameType: number, payload: Uint8Array) => {
    const queued = outgoingFrames.current.then(async () => {
      if (socket.readyState !== WebSocket.OPEN) return;
      const frame = await encryptFrame(frameType, payload);
      if (socket.readyState === WebSocket.OPEN) socket.send(frame);
    });
    outgoingFrames.current = queued.catch((cause: unknown) => {
      setError(cause instanceof Error ? cause.message : "Could not send terminal data.");
    });
    return outgoingFrames.current;
  }, [encryptFrame]);

  const decryptFrame = useCallback(async (frame: Uint8Array) => {
    if (frame.length < HEADER_LENGTH + 16 || frame[0] !== FRAME_VERSION || frame[1] !== 1) {
      throw new Error("Received an invalid session frame.");
    }
    const sequenceBytes = frame.slice(3, HEADER_LENGTH);
    const sequence = new DataView(sequenceBytes.buffer, sequenceBytes.byteOffset, sequenceBytes.byteLength).getBigUint64(0, false);
    if (sequence !== receiveSequence.current) throw new Error("Session frame sequence is invalid.");
    receiveSequence.current += 1n;
    persistSequence(
      activeReceiveSequenceId.current,
      legacyReceiveSequenceId,
      receiveSequence.current.toString(),
    );
    const key = sessionKey.current;
    if (!key) throw new Error("The session key is not available.");
    const header = frame.slice(0, 3);
    const plaintext = await crypto.subtle.decrypt(
      {
        name: "AES-GCM",
        iv: makeNonce(1, sequence),
        additionalData: makeAdditionalData(shareId, header, sequenceBytes),
      },
      key,
      frame.slice(HEADER_LENGTH),
    );
    return { frameType: frame[2], payload: new Uint8Array(plaintext) };
  }, [legacyReceiveSequenceId, shareId]);

  useEffect(() => {
    if (!joinResult || joinResult.state !== "connected" || !noticeAccepted || !terminalHost.current) return;

    const terminal = new Terminal({
      cursorBlink: true,
      convertEol: false,
      fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
      fontSize: 12,
      theme: TERMINAL_THEME,
      scrollback: 2_000,
    });
    const fit = new FitAddon();
    terminal.loadAddon(fit);
    terminal.loadAddon(new WebLinksAddon());
    terminal.open(terminalHost.current);
    const mobileInput = terminalHost.current.querySelector<HTMLTextAreaElement>(".xterm-helper-textarea");
    if (mobileInput) {
      mobileInput.setAttribute("autocorrect", "off");
      mobileInput.setAttribute("autocapitalize", "none");
      mobileInput.setAttribute("autocomplete", "off");
      mobileInput.setAttribute("data-gramm", "false");
      mobileInput.spellcheck = false;
    }
    try {
      const webgl = new WebglAddon();
      webgl.onContextLoss(() => webgl.dispose());
      terminal.loadAddon(webgl);
    } catch {
      // Keep xterm's built-in renderer when WebGL is unavailable.
    }
    fit.fit();
    fitRef.current = fit;
    terminalRef.current = terminal;
    const fitToHost = () => {
      const dimensions = fit.proposeDimensions();
      if (!dimensions) return;
      terminal.resize(wideColumnsRef.current ?? dimensions.cols, dimensions.rows);
    };
    let disposed = false;
    let terminalOperations = Promise.resolve();
    const enqueueTerminalOperation = (operation: () => void | Promise<void>) => {
      const queued = terminalOperations.then(async () => {
        if (!disposed) await operation();
      });
      terminalOperations = queued.catch((cause: unknown) => {
        setError(cause instanceof Error ? cause.message : "The terminal renderer failed.");
      });
      return terminalOperations;
    };
    const enqueueTerminalWrite = (data: Uint8Array | string, afterWrite?: () => void) =>
      enqueueTerminalOperation(() => new Promise<void>((resolve) => {
        terminal.write(data, () => {
          afterWrite?.();
          resolve();
        });
      }));

    const wsScheme = window.location.protocol === "https:" ? "wss:" : "ws:";
    const socket = new WebSocket(`${wsScheme}//${window.location.host}${CONNECT_ROUTE(shareId)}`);
    socket.binaryType = "arraybuffer";
    socketRef.current = socket;
    socket.onopen = () => {
      setStatus("Connected to the local terminal");
      terminal.focus();
      const credit = new Uint8Array(4);
      new DataView(credit.buffer).setUint32(0, INITIAL_CREDIT_BYTES, false);
      void sendEncryptedFrame(socket, FRAME_CREDIT, credit);
      void sendEncryptedFrame(socket, FRAME_RESIZE, new Uint8Array([
        (terminal.cols >> 8) & 0xff, terminal.cols & 0xff,
        (terminal.rows >> 8) & 0xff, terminal.rows & 0xff,
      ]));
    };
    const pingTimer = window.setInterval(() => {
      if (socket.readyState !== WebSocket.OPEN) return;
      const timestamp = Date.now();
      const payload = new Uint8Array(8);
      new DataView(payload.buffer).setBigUint64(0, BigInt(timestamp), false);
      void sendEncryptedFrame(socket, FRAME_PING, payload);
    }, 10_000);
    socket.onclose = () => setStatus("Disconnected — refresh this page to reconnect during the share grace period");
    socket.onerror = () => setError("The terminal connection failed.");
    socket.onmessage = (event: MessageEvent<ArrayBuffer>) => {
      const frame = new Uint8Array(event.data);
      const queued = incomingFrames.current.then(async () => {
        const { frameType, payload } = await decryptFrame(frame);
          if (frameType === FRAME_REPLAY || frameType === FRAME_TERMINAL) {
            if (frameType === FRAME_REPLAY) replaying.current = true;
            await enqueueTerminalWrite(payload, () => {
              pendingCredit.current += payload.length;
              if (pendingCredit.current >= CREDIT_ACK_THRESHOLD && socket.readyState === WebSocket.OPEN) {
                const granted = pendingCredit.current;
                pendingCredit.current = 0;
                const credit = new Uint8Array(4);
                new DataView(credit.buffer).setUint32(0, granted, false);
                void sendEncryptedFrame(socket, FRAME_CREDIT, credit);
              }
            });
          }
          if (frameType === FRAME_CONTROL) {
            const control = JSON.parse(new TextDecoder().decode(payload)) as { type?: string; message?: string };
            if (control.type === "replay_end") replaying.current = false;
            if (control.type === "session_closed") setStatus("The owner ended this share");
            if (control.type === "target_exited") {
              targetExitedRef.current = true;
              targetRestartingRef.current = false;
              setTargetExited(true);
              setTargetRestarting(false);
              setStatus("Terminal session ended");
            }
            if (control.type === "target_restarting") {
              targetRestartingRef.current = true;
              setTargetRestarting(true);
              setStatus("Starting a new terminal session…");
            }
            if (control.type === "target_restarted") {
              targetExitedRef.current = false;
              targetRestartingRef.current = false;
              setTargetExited(false);
              setTargetRestarting(false);
              setStatus("Terminal session restarted");
            }
            if (control.type === "owner_takeover") {
              const enabled = Boolean((control as { enabled?: boolean }).enabled);
              setOwnerHasControl(enabled);
              setStatus(enabled ? "Owner took control; you are watching" : "You have terminal control");
            }
            if (control.message) await enqueueTerminalWrite(`\r\n\x1b[90m${control.message}\x1b[0m\r\n`);
          }
          if (frameType === FRAME_PING && payload.length === 8) {
            const sentAt = Number(new DataView(payload.buffer, payload.byteOffset, 8).getBigUint64(0, false));
            setLatencyMs(Math.max(0, Date.now() - sentAt));
            setStatus("Connected");
          }
      });
      incomingFrames.current = queued.catch((cause: unknown) => {
        setError(cause instanceof Error ? cause.message : "Could not decrypt session data.");
      });
    };

    const inputSubscription = terminal.onData((data) => {
      if (replaying.current || targetExitedRef.current || targetRestartingRef.current || joinResult.read_only || ownerHasControl || socket.readyState !== WebSocket.OPEN) return;
      if (data.length === 1 && ctrlStickyRef.current) {
        const character = data.toUpperCase();
        if (character >= "@" && character <= "_") {
          data = String.fromCharCode(character.charCodeAt(0) - 64);
          ctrlStickyRef.current = false;
          setCtrlSticky(false);
        }
      }
      if (data.length === 1 && altStickyRef.current) {
        data = `\x1b${data}`;
        altStickyRef.current = false;
        setAltSticky(false);
      }
      if ((data.includes("\n") || data.includes("\r")) && data.length > 1 &&
          !window.confirm(`Send ${data.length} characters, including line breaks, to the shared terminal?`)) return;
      if (data.length >= 1_000 && !window.confirm(`Send ${data.length} characters to the shared terminal?`)) return;
      void sendEncryptedFrame(socket, FRAME_TERMINAL, new TextEncoder().encode(data));
    });
    const resizeSubscription = terminal.onResize(({ cols, rows }) => {
      if (targetExitedRef.current || targetRestartingRef.current || joinResult.read_only || ownerHasControl || socket.readyState !== WebSocket.OPEN) return;
      const size = new Uint8Array(4);
      const view = new DataView(size.buffer);
      view.setUint16(0, cols, false);
      view.setUint16(2, rows, false);
      void sendEncryptedFrame(socket, FRAME_RESIZE, size);
    });
    let fitScheduled = false;
    const observer = new ResizeObserver(() => {
      if (fitScheduled) return;
      fitScheduled = true;
      window.requestAnimationFrame(() => {
        fitScheduled = false;
        void enqueueTerminalOperation(fitToHost);
      });
    });
    observer.observe(terminalHost.current);

    return () => {
      disposed = true;
      observer.disconnect();
      window.clearInterval(pingTimer);
      inputSubscription.dispose();
      resizeSubscription.dispose();
      socket.close(1000, "participant closed");
      terminal.dispose();
      socketRef.current = null;
      terminalRef.current = null;
      fitRef.current = null;
    };
  }, [decryptFrame, encryptFrame, sendEncryptedFrame, joinResult, noticeAccepted, ownerHasControl, shareId]);

  const sendMobileInput = useCallback((value: string) => {
    const socket = socketRef.current;
    if (!joinResult || joinResult.state !== "connected" || joinResult.read_only || ownerHasControl ||
        targetExited || targetRestarting || !socket || socket.readyState !== WebSocket.OPEN) return;
    if ((value.includes("\n") || value.includes("\r")) && value.length > 1 &&
        !window.confirm(`Send ${value.length} characters, including line breaks, to the shared terminal?`)) return;
    void sendEncryptedFrame(socket, FRAME_TERMINAL, new TextEncoder().encode(value));
    window.requestAnimationFrame(() => terminalRef.current?.focus());
  }, [joinResult, ownerHasControl, sendEncryptedFrame, targetExited, targetRestarting]);

  const refitTerminal = useCallback(() => {
    const terminal = terminalRef.current;
    const fit = fitRef.current;
    const dimensions = fit?.proposeDimensions();
    if (!terminal || !dimensions) return;
    terminal.resize(wideColumnsRef.current ?? dimensions.cols, dimensions.rows);
  }, []);

  const adjustFontSize = (delta: number) => {
    setFontSize((current) => {
      const next = Math.max(10, Math.min(18, current + delta));
      if (terminalRef.current) terminalRef.current.options.fontSize = next;
      window.requestAnimationFrame(() => {
        refitTerminal();
        terminalRef.current?.focus();
      });
      return next;
    });
  };

  const toggleWideMode = () => {
    const next = wideColumns === null ? 80 : wideColumns === 80 ? 120 : null;
    wideColumnsRef.current = next;
    setWideColumns(next);
    window.requestAnimationFrame(() => {
      refitTerminal();
      terminalRef.current?.focus();
    });
  };

  const copySelection = async () => {
    const selection = terminalRef.current?.getSelection();
    if (!selection) return;
    try {
      await navigator.clipboard.writeText(selection);
      terminalRef.current?.focus();
    } catch {
      setError("Clipboard access is unavailable in this browser.");
    }
  };

  const pasteClipboard = async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (text) sendMobileInput(text);
    } catch {
      setError("Clipboard access is unavailable in this browser.");
    }
  };

  const joined = joinResult?.state === "connected";
  const readOnly = Boolean(joinResult?.read_only || ownerHasControl);
  const latencyClass = latencyMs === null ? "unknown" : latencyMs < 100 ? "good" : latencyMs <= 300 ? "medium" : "slow";
  const shellClasses = [
    "ssh-share-shell",
    joined ? (readOnly ? "is-watching" : "is-driving") : "",
    keyboardOpen && joined ? "keyboard-open" : "",
    wideColumns ? "wide-terminal" : "",
    targetExited ? "target-exited" : "",
  ].filter(Boolean).join(" ");

  return (
    <main className={shellClasses}>
      <header className="ssh-share-header">
        <div className="ssh-share-header-title">
          <strong>Grip SSH</strong>
          <span>{shareId.slice(0, 8)}</span>
        </div>
        <div className="ssh-share-header-status">
          <span className="ssh-share-status">
            <i className={`ssh-share-latency ${latencyClass}`} aria-hidden="true" />
            {status}{latencyMs !== null && ` · ${latencyMs}ms`}
          </span>
          {joinResult && <span className="ssh-share-status">
            {readOnly ? "Watching" : "Driving"}
          </span>}
          {remainingSeconds !== null && remainingSeconds <= 300 && (
            <span className="ssh-share-status ssh-share-expiry">
              {remainingSeconds === 0 ? "Expired" : `Expires ${Math.floor(remainingSeconds / 60)}m ${remainingSeconds % 60}s`}
            </span>
          )}
        </div>
      </header>
      <section className={`ssh-share-consent${joinResult ? " is-joined" : ""}`} aria-live="polite">
        {!joinResult && (
          <>
            <strong>The owner can watch this terminal session.</strong>
            <p>Commands echoed in the terminal and terminal output are visible to the owner. Hidden password input is not mirrored.</p>
            {shareInfo && <p>
              {shareInfo.read_only ? "This is a read-only share." : "One participant will be able to drive the terminal; other viewers are read-only."}
              {shareInfo.require_approval ? " The owner must approve your request." : ""}
              {remainingSeconds !== null ? ` Expires in ${Math.floor(remainingSeconds / 60)}m ${remainingSeconds % 60}s.` : ""}
            </p>}
            <label>
              <input
                type="checkbox"
                checked={noticeAccepted}
                onChange={(event) => setNoticeAccepted(event.target.checked)}
              />
              I understand the owner can observe this session.
            </label>
            <button type="button" disabled={!noticeAccepted || busy} onClick={() => void join()}>
              {busy ? "Joining…" : "Join terminal"}
            </button>
          </>
        )}
        {joinResult && (
          <details className="ssh-share-info">
            <summary>ⓘ Session info</summary>
            <p>The owner can watch terminal output and visible command echo. Hidden password input is not mirrored.</p>
            <p>{readOnly ? "You are watching this shared terminal." : "You are driving; other participants are read-only."}</p>
          </details>
        )}
        {joinResult?.state === "pending_approval" && (
          <button type="button" disabled={busy} onClick={() => void join()}>
            Check approval
          </button>
        )}
        {joined && targetExited && !readOnly && (
          <button
            type="button"
            disabled={targetRestarting || socketRef.current?.readyState !== WebSocket.OPEN}
            onClick={() => {
              const socket = socketRef.current;
              if (!socket || socket.readyState !== WebSocket.OPEN) return;
              targetRestartingRef.current = true;
              setTargetRestarting(true);
              setStatus("Starting a new terminal session…");
              void sendEncryptedFrame(
                socket,
                FRAME_CONTROL,
                new TextEncoder().encode(JSON.stringify({ type: "target_restart" })),
              );
            }}
          >
            {targetRestarting ? "Starting terminal…" : "Rejoin terminal"}
          </button>
        )}
        {error && <p role="alert">{error}</p>}
      </section>
      <div className={`ssh-share-terminal${wideColumns ? " is-wide" : ""}`} ref={terminalHost} aria-label="Shared terminal" />
      {joined && (
        <div className="ssh-share-keybar" role="toolbar" aria-label="Terminal keys">
          <button type="button" onClick={() => sendMobileInput("\x1b")}>Esc</button>
          <button type="button" onClick={() => sendMobileInput("\t")}>Tab</button>
          <button type="button" aria-pressed={ctrlSticky} className={ctrlSticky ? "active" : ""}
            onClick={() => { const next = !ctrlStickyRef.current; ctrlStickyRef.current = next; setCtrlSticky(next); terminalRef.current?.focus(); }}>Ctrl</button>
          <button type="button" aria-pressed={altSticky} className={altSticky ? "active" : ""}
            onClick={() => { const next = !altStickyRef.current; altStickyRef.current = next; setAltSticky(next); terminalRef.current?.focus(); }}>Alt</button>
          <button type="button" aria-label="Arrow up" onClick={() => sendMobileInput("\x1b[A")}>↑</button>
          <button type="button" aria-label="Arrow down" onClick={() => sendMobileInput("\x1b[B")}>↓</button>
          <button type="button" aria-label="Arrow left" onClick={() => sendMobileInput("\x1b[D")}>←</button>
          <button type="button" aria-label="Arrow right" onClick={() => sendMobileInput("\x1b[C")}>→</button>
          <button type="button" onClick={() => sendMobileInput("\x03")}>^C</button>
          <button type="button" aria-label="Copy selection" onClick={() => void copySelection()}>Copy</button>
          <button type="button" aria-label="Paste from clipboard" onClick={() => void pasteClipboard()}>Paste</button>
          <button type="button" aria-label="Decrease font size" onClick={() => adjustFontSize(-1)}>A−</button>
          <span className="ssh-share-font-size">{fontSize}px</span>
          <button type="button" aria-label="Increase font size" onClick={() => adjustFontSize(1)}>A+</button>
          <button type="button" aria-pressed={wideColumns !== null} onClick={toggleWideMode}>
            {wideColumns === null ? "Wide 80" : wideColumns === 80 ? "Wide 120" : "Fit"}
          </button>
        </div>
      )}
    </main>
  );
}
