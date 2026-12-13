SHELL := /bin/sh

.DEFAULT_GOAL := help

-include .env

COMPOSE_PROJECT_NAME ?= grip
COMPOSE ?= docker compose --project-name $(COMPOSE_PROJECT_NAME)

GRIP_EDGE_PORT ?= 8787
EDGE_HOST ?= 127.0.0.1
EDGE_URL ?= http://$(EDGE_HOST):$(GRIP_EDGE_PORT)

TOKEN ?= dev-token
OWNER_ID ?= dev-owner
TUNNEL_NAME ?= quickstart
TUNNEL_PROTOCOL ?= http
DEST_PORT ?= 3000
TUNNEL_ID ?= 01khnmrv31bsawtp3k4t0p44dv
IDEMPOTENCY_KEY ?= make-$(TUNNEL_NAME)-create-1
DELETE_IDEMPOTENCY_KEY ?= make-$(TUNNEL_ID)-delete-1

.PHONY: help env-init up down restart ps logs health token-validate api-create api-list api-delete quickstart
.PHONY: status status-live run-edge fmt clippy test test-e2e test-all phase-checks
.PHONY: deploy deploy-prod

DEPLOY_SERVER ?=
DEPLOY_USER ?= root
DEPLOY_SEED_OWNER_ID ?= grip-owner
DEPLOY_TUNNEL_BASE_DOMAIN ?=
DEPLOY_CONTROL_DOMAIN ?=
DEPLOY_FORWARD_HOST ?= 127.0.0.1
export DEPLOY_SERVER DEPLOY_USER DEPLOY_SEED_OWNER_ID DEPLOY_TUNNEL_BASE_DOMAIN DEPLOY_CONTROL_DOMAIN DEPLOY_FORWARD_HOST
export GRIP_SEED_TOKEN CLOUDFLARE_API_TOKEN

help: ## Show available targets.
	@awk 'BEGIN {FS = ":.*##"; printf "\nUsage: make <target>\n\nTargets:\n"} /^[a-zA-Z0-9_.-]+:.*##/ {printf "  %-20s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

env-init: ## Create .env from .env.sample when missing.
	@if [ -f .env ]; then \
		echo ".env already exists"; \
	else \
		cp .env.sample .env; \
		echo "Created .env from .env.sample"; \
	fi

up: env-init ## Build and start docker compose stack.
	$(COMPOSE) up --build -d --remove-orphans

down: ## Stop docker compose stack.
	$(COMPOSE) down --remove-orphans

restart: ## Restart docker compose stack.
	$(MAKE) down
	$(MAKE) up

ps: ## Show docker compose service status.
	$(COMPOSE) ps

logs: ## Tail grip-edge logs.
	$(COMPOSE) logs -f grip-edge

health: ## Check edge health endpoint.
	curl -fsS "$(EDGE_URL)/healthz"
	@echo

token-validate: ## Validate seeded token against control API.
	curl -fsS \
		-H "Authorization: Bearer $(TOKEN)" \
		"$(EDGE_URL)/v1/tokens/validate"
	@echo

api-create: ## Create tunnel via control API v1.
	curl -fsS \
		-H "Authorization: Bearer $(TOKEN)" \
		-H "Idempotency-Key: $(IDEMPOTENCY_KEY)" \
		-H "Content-Type: application/json" \
		-d '{"name":"$(TUNNEL_NAME)","protocol":"$(TUNNEL_PROTOCOL)","destination_port":$(DEST_PORT)}' \
		"$(EDGE_URL)/v1/tunnels"
	@echo

api-list: ## List tunnels for current token owner.
	curl -fsS \
		-H "Authorization: Bearer $(TOKEN)" \
		"$(EDGE_URL)/v1/tunnels"
	@echo

api-delete: ## Delete tunnel (set TUNNEL_ID=<id>).
	curl -fsS -X DELETE \
		-H "Authorization: Bearer $(TOKEN)" \
		-H "Idempotency-Key: $(DELETE_IDEMPOTENCY_KEY)" \
		"$(EDGE_URL)/v1/tunnels/$(TUNNEL_ID)"
	@echo

quickstart: ## Run quickstart flow against local edge (requires edge running).
	$(MAKE) health
	$(MAKE) token-validate
	$(MAKE) api-create
	$(MAKE) api-list
	$(MAKE) status

status: ## Render non-live CLI status output.
	cargo run --bin grip -- status

status-live: ## Render live CLI status output.
	cargo run --bin grip -- status --live

run-edge: ## Run grip-edge natively on local machine.
	GRIP_EDGE_LISTEN_ADDR=0.0.0.0:$(GRIP_EDGE_PORT) \
	GRIP_SEED_OWNER_ID=$(OWNER_ID) \
	GRIP_SEED_TOKEN=$(TOKEN) \
	cargo run --bin grip-edge

fmt: ## Format all Rust code.
	cargo fmt --all

clippy: ## Run clippy checks.
	cargo clippy --all-targets -- -D warnings

test: ## Run default Rust test suite.
	cargo test

test-e2e: ## Run quickstart + Edge UI smoke e2e integration tests.
	cargo test --test e2e_quickstart --test e2e_edge_ui_smoke -- --nocapture

test-all: ## Run full Rust test matrix.
	cargo test --all-targets

phase-checks: ## Run all phase check scripts in scripts/.
	@set -e; \
	found=0; \
	for script in scripts/*-check.sh; do \
		[ -f "$$script" ] || continue; \
		found=1; \
		echo "==> $$script"; \
		bash "$$script"; \
	done; \
	if [ "$$found" -eq 0 ]; then \
		echo "No phase check scripts found"; \
	fi

deploy: ## Provision systemd grip-edge on the configured deployment host.
	bash scripts/deploy.sh

deploy-prod: deploy ## Backward-compatible alias for `make deploy`.
