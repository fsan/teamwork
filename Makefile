SHELL := /bin/bash
.DEFAULT_GOAL := help

.PHONY: help build serve down logs ps restart clean clear test check

help:
	@echo "Stormo — web UI for Pi agents running inside Herdr"
	@echo ""
	@echo "  make build    Build all Docker images"
	@echo "  make serve    Start the stack (builds if needed) in the background"
	@echo "  make down     Stop and remove the stack"
	@echo "  make logs     Follow logs from all services"
	@echo "  make ps       Show service status"
	@echo "  make restart  Restart the stack"
	@echo "  make clear    Stop stack, delete all volumes and built images (fresh start)"
	@echo "  make clean    Alias for make clear"
	@echo ""
	@echo "Open http://localhost:$${PORT:-3000} after make serve."

build:
	docker compose build

serve:
	docker compose up -d --build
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
	docker compose restart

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
