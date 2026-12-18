SHELL := /bin/bash
.DEFAULT_GOAL := help

.PHONY: help build serve down logs ps restart clean test check

help:
	@echo "Herdr Chat — web UI for Pi agents running inside Herdr"
	@echo ""
	@echo "  make build    Build all Docker images"
	@echo "  make serve    Start the stack (builds if needed) in the background"
	@echo "  make down     Stop and remove the stack"
	@echo "  make logs     Follow logs from all services"
	@echo "  make ps       Show service status"
	@echo "  make restart  Restart the stack"
	@echo "  make clean    Remove containers, volumes and built images"
	@echo ""
	@echo "Open http://localhost:$${PORT:-3000} after make serve."

build:
	docker compose build

serve:
	docker compose up -d --build
	@echo ""
	@echo "Herdr Chat is starting at http://localhost:$${PORT:-3000}"
	@echo "Run 'make logs' to follow startup, or 'make ps' to check health."

down:
	docker compose down

logs:
	docker compose logs -f --tail=200

ps:
	docker compose ps

restart:
	docker compose restart

clean:
	docker compose down -v --remove-orphans
	docker compose down --rmi local --remove-orphans || true

check:
	docker compose config --quiet
