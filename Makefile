SHELL := /bin/bash
.DEFAULT_GOAL := help

.PHONY: help build serve down logs ps restart clean clear test check

# Build/start options:
#   make CACHE=0 build              # disable Docker build cache
#   make RECREATE=1 build           # build, then force-recreate running containers
#   make RECREATE=1 serve           # build, then force-recreate containers on start
CACHE ?= 1
RECREATE ?= 0
# Landlock is enabled on normal filesystems and automatically disabled on
# macOS Docker Desktop FUSE/virtiofs bind mounts (seccomp still runs).
# 0 = disable Landlock everywhere by default; 1 = enabled by default
LANDLOCK_ENABLED ?= 1
# Only used when Landlock is enabled:
# 0 = strictly enforce Landlock (hard error if workspace preflight fails)
# 1 = auto-disable Landlock on macOS FUSE bind mounts / failed preflight
LANDLOCK_AUTO_DISABLE ?= 1
BUILD_FLAGS := $(if $(filter 0,$(CACHE)),--no-cache,)
RECREATE_FLAGS := $(if $(filter 1,$(RECREATE)),--force-recreate,)
STORMO_LANDLOCK_ENABLED := $(LANDLOCK_ENABLED)
STORMO_LANDLOCK_AUTO_DISABLE := $(LANDLOCK_AUTO_DISABLE)
export STORMO_LANDLOCK_ENABLED STORMO_LANDLOCK_AUTO_DISABLE

define maybe_recreate
	@if [ "$(RECREATE)" = "1" ]; then \
		if [ -n "$$(docker compose ps -q)" ]; then \
			docker compose up -d --force-recreate --no-build; \
		fi; \
	fi
endef

help:
	@echo "Stormo — web UI for Pi agents running inside Roost"
	@echo ""
	@echo "  make build    Build all Docker images"
	@echo "  make serve    Build and start the stack in the background"
	@echo "  make down     Stop and remove the stack"
	@echo "  make logs     Follow logs from all services"
	@echo "  make ps       Show service status"
	@echo "  make restart  Restart the stack"
	@echo "  make clear    Stop stack, delete all volumes and built images (fresh start)"
	@echo "  make clean    Alias for make clear"
	@echo ""
	@echo "  make CACHE=0 build      Rebuild images without Docker build cache"
	@echo "  make RECREATE=1 build   Rebuild and force-recreate running containers"
	@echo "  make RECREATE=1 serve   Force-recreate containers when starting"
	@echo "  make LANDLOCK_ENABLED=0 build  Disable Landlock everywhere by default"
	@echo "  make LANDLOCK_AUTO_DISABLE=0 build  Enforce Landlock strictly (even on macOS FUSE mounts)"
	@echo ""
	@echo "Open http://localhost:$${PORT:-3000} after make serve."

build:
	docker compose build $(BUILD_FLAGS)
	$(maybe_recreate)

serve: build
	docker compose up -d
	@echo ""
	@echo "Stormo is starting at http://localhost:$${PORT:-3000}"
	@echo "Run 'make logs' to follow startup, or 'make ps' to check health."

down:
	docker compose down

logs:
	docker compose logs -f --tail=200

ps:
	docker compose ps

restart:
	$(if $(filter 1,$(RECREATE)),docker compose up -d --force-recreate --no-build,docker compose restart)

clear:
	docker compose down -v --remove-orphans
	@# Remove any leftover project volumes not deleted by `down -v`.
	@for v in $$(docker volume ls -q --filter label=com.docker.compose.project=stormo); do \
		docker volume rm -f $$v >/dev/null 2>&1 || true; \
	done
	docker compose down --rmi local --remove-orphans || true
	@echo "Cleared containers, volumes and local images."

clean: clear

check:
	docker compose config --quiet
