import React from "react";
import { createRoot } from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { App } from "./App";
import { SshShare } from "./SshShare";
import "./styles.css";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      refetchOnWindowFocus: false,
    },
  },
});

const rootEl = document.getElementById("root");
if (!rootEl) {
  throw new Error("Missing #root element");
}

const sshShareId = document
  .querySelector<HTMLMetaElement>('meta[name="grip-ssh-share-id"]')
  ?.content.trim();

createRoot(rootEl).render(
  <React.StrictMode>
    <QueryClientProvider client={queryClient}>
      {sshShareId ? <SshShare shareId={sshShareId} /> : <App />}
    </QueryClientProvider>
  </React.StrictMode>
);
