# Makefile for Synchaven – shortcuts for the commands described in README.md.
# `make` or `make help` lists the targets.

SHELL := bash
.SHELLFLAGS := -eu -o pipefail -c
.DEFAULT_GOAL := help

CARGO   ?= cargo
NPM     ?= npm
COMPOSE ?= docker compose

BACKEND  := backend
FRONTEND := frontend
ANDROID  := Android

VERSION := $(shell sed -n 's/^[[:space:]]*version[[:space:]]*[=:][[:space:]]*//p' version.properties | head -n1 | tr -d '\r' | sed 's/[[:space:]]*$$//')

# Written by `npm ci`; reinstalls the dependencies when package-lock.json changes
NODE_MODULES := $(FRONTEND)/node_modules/.package-lock.json

.PHONY: help all deps dev dev-backend dev-frontend build build-backend build-frontend run \
        test test-backend test-e2e test-android typecheck check fmt fmt-check lint \
        gen-api check-api docker up down logs android clean version

##@ General

help: ## Show this help
	@awk 'BEGIN {FS = ":.*##"} \
	  /^##@/ {printf "\n\033[1m%s\033[0m\n", substr($$0, 5)} \
	  /^[a-zA-Z0-9_-]+:.*##/ {printf "  \033[36m%-15s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

all: build ## Same as build

version: ## Print the version from version.properties
	@echo $(VERSION)

deps: $(NODE_MODULES) ## Install the web UI's npm dependencies

$(NODE_MODULES): $(FRONTEND)/package.json $(FRONTEND)/package-lock.json
	cd $(FRONTEND) && $(NPM) ci --no-audit --no-fund
	@touch $@

##@ Development

dev: $(NODE_MODULES) ## Run backend (:8080) and web UI with hot reload (:5173) together
	@trap 'kill $$(jobs -p) 2>/dev/null || true' EXIT; \
	(cd $(BACKEND) && exec $(CARGO) run) & \
	(cd $(FRONTEND) && exec $(NPM) run dev) & \
	wait -n

dev-backend: ## Run only the backend (http://localhost:8080)
	cd $(BACKEND) && $(CARGO) run

dev-frontend: $(NODE_MODULES) ## Run only the web UI with hot reload (http://localhost:5173)
	cd $(FRONTEND) && $(NPM) run dev

##@ Build

build: build-backend build-frontend ## Build backend (release) and web UI

build-backend: ## Build the backend in release mode
	cd $(BACKEND) && $(CARGO) build --release --locked

build-frontend: $(NODE_MODULES) ## Build the web UI into frontend/dist
	cd $(FRONTEND) && $(NPM) run build

run: build ## Build everything and serve the web UI from the release backend (http://localhost:8080)
	cd $(BACKEND) && STATIC_DIR=../$(FRONTEND)/dist ./target/release/synchaven

##@ Tests and checks

test: test-backend typecheck ## Backend tests and web UI type check

test-backend: ## Run the backend tests
	cd $(BACKEND) && $(CARGO) test --workspace --locked

typecheck: $(NODE_MODULES) ## Type-check the web UI and the E2E tests
	cd $(FRONTEND) && $(NPM) run typecheck

test-e2e: $(NODE_MODULES) ## Run the Playwright end-to-end tests (needs `npx playwright install chromium` once)
	cd $(FRONTEND) && $(NPM) run test:e2e

test-android: ## Run the Android unit tests
	cd $(ANDROID) && ./gradlew testDebugUnitTest

check: fmt-check test-backend typecheck build-frontend check-api ## Everything CI checks except E2E and Android

fmt: ## Format the backend code
	cd $(BACKEND) && $(CARGO) fmt --all

fmt-check: ## Check the backend formatting
	cd $(BACKEND) && $(CARGO) fmt --all --check

lint: ## Run clippy on the backend
	cd $(BACKEND) && $(CARGO) clippy --workspace --locked --all-targets

##@ API types

gen-api: $(NODE_MODULES) ## Regenerate frontend/src/api/schema.gen.ts from the backend's OpenAPI description
	cd $(FRONTEND) && $(NPM) run gen:api

check-api: $(NODE_MODULES) ## Fail if frontend/src/api/schema.gen.ts is out of date
	cd $(FRONTEND) && $(NPM) run check:api

##@ Docker

docker: ## Build the Docker image (build.sh) and record it in .env
	./build.sh

up: ## Start the container with docker compose
	$(COMPOSE) up -d

down: ## Stop the container
	$(COMPOSE) down

logs: ## Follow the container logs
	$(COMPOSE) logs -f

##@ Android

android: ## Build the release APK (signed if the ANDROID_* variables are set)
	cd $(ANDROID) && ./gradlew assembleRelease

##@ Cleanup

clean: ## Remove build output (keeps backend/data and node_modules)
	cd $(BACKEND) && $(CARGO) clean
	rm -rf $(FRONTEND)/dist $(FRONTEND)/e2e/.report $(FRONTEND)/e2e/.results
	rm -rf $(ANDROID)/build $(ANDROID)/app/build
