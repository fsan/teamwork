use serde_json::{json, Value};

/// OpenAPI 3.0 description of the Stormo REST + SSE API.
pub fn spec() -> Value {
    json!({
        "openapi": "3.0.3",
        "info": {
            "title": "Stormo API",
            "version": "0.1.0",
            "description": "REST and SSE API for managing Pi agents and teams running inside Roost, including conversations, skills, network policies, templates, settings, and workspace exports. Interactive documentation is also available at /docs.",
        },
        "servers": [
            { "url": "/", "description": "Current Stormo server" }
        ],
        "tags": [
            { "name": "Health & state", "description": "Server state, SSE events, and configured models." },
            { "name": "Chats", "description": "Create, inspect, prompt, and control agents." },
            { "name": "Teams", "description": "Create and coordinate multi-agent teams." },
            { "name": "Messages & media", "description": "Conversation transcripts, attachments, and images." },
            { "name": "Skills", "description": "Create, search, select, upload, and delete Pi skills." },
            { "name": "Network", "description": "Per-chat egress policy and proxy access logs." },
            { "name": "Workspaces", "description": "Workspace usage, exports, archive, and deletion." },
            { "name": "Settings & templates", "description": "Defaults for new agents and saved chat/team templates." }
        ],
        "paths": {
            "/api/health": {
                "get": {
                    "tags": ["Health & state"],
                    "summary": "Liveness and Roost connection status",
                    "responses": {
                        "200": {
                            "description": "Health payload",
                            "content": { "application/json": { "schema": { "type": "object" } } }
                        }
                    }
                }
            },
            "/api/state": {
                "get": {
                    "tags": ["Health & state"],
                    "summary": "Full AppView snapshot",
                    "description": "Returns connected state, Roost version, network backend, workspaces, and chats.",
                    "responses": {
                        "200": {
                            "description": "Current app view",
                            "content": { "application/json": { "schema": { "type": "object" } } }
                        }
                    }
                }
            },
            "/api/events": {
                "get": {
                    "tags": ["Health & state"],
                    "summary": "Global SSE stream of state snapshots",
                    "description": "text/event-stream. Emits a `state` event immediately and whenever the polled AppView changes. Use /api/chats/{id}/events for conversation messages.",
                    "responses": {
                        "200": {
                            "description": "SSE stream of `state` events",
                            "content": { "text/event-stream": { "schema": { "type": "string" } } }
                        }
                    }
                }
            },
            "/api/models": {
                "get": {
                    "tags": ["Health & state"],
                    "summary": "Configured provider and model suggestions",
                    "responses": {
                        "200": {
                            "description": "Default provider/model and provider catalogue",
                            "content": { "application/json": { "schema": { "type": "object" } } }
                        }
                    }
                }
            },
            "/api/settings": {
                "get": {
                    "tags": ["Settings & templates"],
                    "summary": "Effective defaults and stored overrides",
                    "responses": {
                        "200": {
                            "description": "Settings",
                            "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Settings" } } }
                        }
                    }
                },
                "put": {
                    "tags": ["Settings & templates"],
                    "summary": "Update app defaults",
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/SettingsUpdateRequest" },
                                "example": {
                                    "defaults": {
                                        "provider": "ollama",
                                        "model": "deepseek-v4.1-flash:1214-cloud",
                                        "cwd": "/workspace",
                                        "network_policy": "allowlist",
                                        "network_allow": ["github.com"]
                                    }
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": {
                            "description": "Updated settings",
                            "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Settings" } } }
                        },
                        "400": { "$ref": "#/components/responses/BadRequest" }
                    }
                }
            },
            "/api/providers": {
                "get": {
                    "tags": ["Settings & templates"],
                    "summary": "List provider templates",
                    "responses": {
                        "200": {
                            "description": "Provider templates",
                            "content": { "application/json": { "schema": { "type": "object", "properties": { "providers": { "type": "array", "items": { "$ref": "#/components/schemas/ProviderTemplate" } } } } } }
                        }
                    }
                },
                "post": {
                    "tags": ["Settings & templates"],
                    "summary": "Create a provider template",
                    "requestBody": {
                        "required": true,
                        "content": { "application/json": { "schema": { "$ref": "#/components/schemas/ProviderTemplate" } } }
                    },
                    "responses": {
                        "200": { "description": "Created provider template" },
                        "400": { "$ref": "#/components/responses/BadRequest" }
                    }
                }
            },
            "/api/providers/{id}": {
                "put": {
                    "tags": ["Settings & templates"],
                    "summary": "Update a provider template",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "requestBody": {
                        "required": true,
                        "content": { "application/json": { "schema": { "$ref": "#/components/schemas/ProviderTemplate" } } }
                    },
                    "responses": {
                        "200": { "description": "Updated provider template" },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                },
                "delete": {
                    "tags": ["Settings & templates"],
                    "summary": "Delete a provider template",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": {
                        "200": { "description": "Deleted provider template" },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/templates": {
                "get": {
                    "tags": ["Settings & templates"],
                    "summary": "List chat/team templates",
                    "parameters": [
                        {
                            "name": "kind",
                            "in": "query",
                            "schema": { "type": "string", "enum": ["chat", "team"] },
                            "description": "Optional filter by template kind"
                        }
                    ],
                    "responses": {
                        "200": {
                            "description": "Templates sorted by most recently updated",
                            "content": { "application/json": { "schema": { "type": "object" } } }
                        },
                        "400": { "$ref": "#/components/responses/BadRequest" }
                    }
                },
                "post": {
                    "tags": ["Settings & templates"],
                    "summary": "Create or update a template",
                    "description": "Upserts by kind and case-insensitive name.",
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/CreateTemplateRequest" },
                                "example": {
                                    "name": "Demo agent",
                                    "kind": "chat",
                                    "data": {
                                        "title": "Demo",
                                        "cwd": "/workspace",
                                        "skills": [],
                                        "network": { "mode": "none", "allow": [] }
                                    }
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": {
                            "description": "Saved template",
                            "content": { "application/json": { "schema": { "type": "object" } } }
                        },
                        "400": { "$ref": "#/components/responses/BadRequest" }
                    }
                }
            },
            "/api/templates/{id}": {
                "delete": {
                    "tags": ["Settings & templates"],
                    "summary": "Delete a template",
                    "parameters": [{ "$ref": "#/components/parameters/Id" }],
                    "responses": {
                        "200": { "description": "Deleted", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/skills": {
                "get": {
                    "tags": ["Skills"],
                    "summary": "List, search, and filter skills",
                    "description": "Scans the library recursively. Session-only uploads are included only with include_session=true.",
                    "parameters": [
                        {
                            "name": "q",
                            "in": "query",
                            "schema": { "type": "string" },
                            "description": "Case-insensitive substring/fuzzy search over id, name, and description"
                        },
                        {
                            "name": "id",
                            "in": "query",
                            "schema": { "type": "string" },
                            "description": "Filter to one skill id or name"
                        },
                        {
                            "name": "include_session",
                            "in": "query",
                            "schema": { "type": "boolean", "default": false },
                            "description": "Include session-only uploads (marked source=session, session_only=true)"
                        }
                    ],
                    "responses": {
                        "200": {
                            "description": "Skill list",
                            "content": {
                                "application/json": {
                                    "schema": {
                                        "type": "object",
                                        "properties": {
                                            "skills": { "type": "array", "items": { "$ref": "#/components/schemas/Skill" } },
                                            "skills_dir": { "type": "string" },
                                            "user_skills_dir": { "type": "string" },
                                            "query": { "type": "string" },
                                            "include_session": { "type": "boolean" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                },
                "post": {
                    "tags": ["Skills"],
                    "summary": "Create or update a user library skill from JSON",
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/CreateSkillRequest" },
                                "example": {
                                    "name": "release-notes",
                                    "description": "Draft release notes from git history",
                                    "content": "# Release notes\n\nSummarize merged changes."
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": {
                            "description": "Skill created or updated",
                            "content": { "application/json": { "schema": { "type": "object" } } }
                        },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "409": { "$ref": "#/components/responses/Conflict" }
                    }
                },
                "delete": {
                    "tags": ["Skills"],
                    "summary": "Delete a user-uploaded library skill",
                    "parameters": [
                        {
                            "name": "id",
                            "in": "query",
                            "required": true,
                            "schema": { "type": "string" },
                            "description": "Library skill id or name"
                        }
                    ],
                    "responses": {
                        "200": { "description": "Deleted", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/skills/template": {
                "get": {
                    "tags": ["Skills"],
                    "summary": "Download starter skill zip",
                    "description": "Returns skill-template.zip containing my-skill/SKILL.md and my-skill/scripts/example.sh.",
                    "responses": {
                        "200": {
                            "description": "Zip archive",
                            "content": { "application/zip": { "schema": { "type": "string", "format": "binary" } } }
                        }
                    }
                }
            },
            "/api/skills/upload": {
                "post": {
                    "tags": ["Skills"],
                    "summary": "Upload skill archive(s)",
                    "description": "Accepts a .zip, .tar, or .tar.gz archive containing one or more SKILL.md folders (or a root SKILL.md).",
                    "parameters": [
                        {
                            "name": "save",
                            "in": "query",
                            "schema": { "type": "boolean", "default": false },
                            "description": "true persists into the library; false makes session-only skills"
                        }
                    ],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "multipart/form-data": {
                                "schema": {
                                    "type": "object",
                                    "required": ["file"],
                                    "properties": {
                                        "file": { "type": "string", "format": "binary" }
                                    }
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": {
                            "description": "Uploaded skill descriptors",
                            "content": { "application/json": { "schema": { "type": "object" } } }
                        },
                        "400": { "$ref": "#/components/responses/BadRequest" }
                    }
                }
            },
            "/api/chats": {
                "get": {
                    "tags": ["Chats"],
                    "summary": "List running chats/agents",
                    "parameters": [
                        { "name": "workspace_id", "in": "query", "schema": { "type": "string" } },
                        { "name": "team_id", "in": "query", "schema": { "type": "string" } },
                        { "name": "status", "in": "query", "schema": { "type": "string" }, "description": "starting, working, blocked, idle, done, or exited" },
                        { "name": "q", "in": "query", "schema": { "type": "string" }, "description": "Search title, agent, workspace, cwd, model, preview, and id" }
                    ],
                    "responses": {
                        "200": {
                            "description": "Chat views",
                            "content": {
                                "application/json": {
                                    "schema": {
                                        "type": "object",
                                        "properties": {
                                            "chats": { "type": "array", "items": { "$ref": "#/components/schemas/ChatView" } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                },
                "post": {
                    "tags": ["Chats"],
                    "summary": "Create an agent chat",
                    "description": "Starts a new Roost workspace/tab or adds a tab to an existing workspace and launches Pi with the selected skills and network policy.",
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/CreateChatRequest" },
                                "example": {
                                    "title": "Build helper",
                                    "cwd": "/workspace",
                                    "provider": "ollama",
                                    "model": "deepseek-v4.1-flash:1214-cloud",
                                    "system_prompt": "You are terse.",
                                    "skills": ["code-review", "plan-first"],
                                    "skill_tools": [],
                                    "allow_skill_tools": false,
                                    "network": { "mode": "allowlist", "allow": ["github.com"] }
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": {
                            "description": "Created chat",
                            "content": { "application/json": { "schema": { "type": "object" } } }
                        },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "503": { "$ref": "#/components/responses/ServiceUnavailable" }
                    }
                }
            },
            "/api/chats/{id}": {
                "get": {
                    "tags": ["Chats"],
                    "summary": "Get one chat/agent view",
                    "parameters": [{ "$ref": "#/components/parameters/ChatId" }],
                    "responses": {
                        "200": {
                            "description": "Chat view",
                            "content": { "application/json": { "schema": { "type": "object" } } }
                        },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                },
                "patch": {
                    "tags": ["Chats"],
                    "summary": "Rename a chat or edit its settings",
                    "description": "Updates any provided chat settings: title, agent_name, provider, model, cwd, system_prompt, skills, skill_tools, allow_skill_tools, network (or network_policy/network_allow), and limits. Title/network/limits apply live; other settings are stored for the chat metadata and future restores.",
                    "parameters": [{ "$ref": "#/components/parameters/ChatId" }],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "properties": {
                                        "title": { "type": "string" },
                                        "agent_name": { "type": "string" },
                                        "provider": { "type": "string" },
                                        "model": { "type": "string" },
                                        "cwd": { "type": "string" },
                                        "system_prompt": { "type": "string" },
                                        "skills": { "type": "array", "items": { "type": "string" } },
                                        "skill_tools": { "type": "array", "items": { "type": "string" }, "description": "Subset of skills whose bundled binaries/scripts may execute" },
                                        "allow_skill_tools": { "type": "boolean" },
                                        "network": { "$ref": "#/components/schemas/NetworkPolicy" },
                                        "network_policy": { "type": "string" },
                                        "network_allow": { "type": "array", "items": { "type": "string" } },
                                        "limits": { "$ref": "#/components/schemas/ExecutionLimits" }
                                    }
                                },
                                "example": { "title": "Renamed agent", "model": "deepseek-v4.1-flash:1214-cloud" }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Updated", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                },
                "delete": {
                    "tags": ["Chats"],
                    "summary": "Close a chat/pane and remove metadata",
                    "parameters": [{ "$ref": "#/components/parameters/ChatId" }],
                    "responses": {
                        "200": { "description": "Deleted", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/chats/{id}/events": {
                "get": {
                    "tags": ["Chats", "Messages & media"],
                    "summary": "Per-chat SSE conversation stream",
                    "description": "text/event-stream. Emits `snapshot` on connect, `chat` on metadata/status changes, `messages` when the Pi session changes (SSE id = message_revision), `state` on disconnect, and `deleted` when the chat disappears.",
                    "parameters": [{ "$ref": "#/components/parameters/ChatId" }],
                    "responses": {
                        "200": {
                            "description": "SSE conversation stream",
                            "content": { "text/event-stream": { "schema": { "type": "string" } } }
                        },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/chats/{id}/messages": {
                "get": {
                    "tags": ["Messages & media"],
                    "summary": "Fetch parsed conversation",
                    "parameters": [
                        { "$ref": "#/components/parameters/ChatId" },
                        {
                            "name": "offset",
                            "in": "query",
                            "required": false,
                            "description": "Only return messages at this zero-based index or later",
                            "schema": { "type": "integer", "minimum": 0 }
                        }
                    ],
                    "responses": {
                        "200": {
                            "description": "Conversation snapshot",
                            "content": { "application/json": { "schema": { "$ref": "#/components/schemas/ChatMessages" } } }
                        },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                },
                "post": {
                    "tags": ["Messages & media"],
                    "summary": "Send a prompt (with optional image attachments)",
                    "description": "Delivers the prompt through Roost agent.prompt. If the agent process has stopped/exited, Stormo first restarts it from its saved resume command, waits for it to become ready, and includes the recorded exit cause plus an instruction to avoid repeating it before the user's message.",
                    "parameters": [{ "$ref": "#/components/parameters/ChatId" }],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/SendMessageRequest" },
                                "example": { "text": "Say hello" }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Prompt submitted", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "404": { "$ref": "#/components/responses/NotFound" },
                        "409": { "$ref": "#/components/responses/Conflict" },
                        "413": { "description": "Attachment too large", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } } }
                    }
                }
            },
            "/api/chats/{id}/usage": {
                "get": {
                    "tags": ["Chats"],
                    "summary": "Agent-scoped token usage analytics",
                    "description": "Returns token usage only for this agent/chat; includes the same totals, agents, series, and events shape as workspace usage.",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "from_ms", "in": "query", "schema": { "type": "integer" } },
                        { "name": "to_ms", "in": "query", "schema": { "type": "integer" } },
                        { "name": "bucket_ms", "in": "query", "schema": { "type": "integer" } }
                    ],
                    "responses": {
                        "200": { "description": "Agent usage totals, agent row, series, and events", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/chats/{id}/pause": {
                "post": {
                    "tags": ["Chats"],
                    "summary": "Pause the current run (Esc)",
                    "parameters": [{ "$ref": "#/components/parameters/ChatId" }],
                    "responses": {
                        "200": { "description": "Paused", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" },
                        "409": { "$ref": "#/components/responses/Conflict" }
                    }
                }
            },
            "/api/chats/{id}/resume": {
                "post": {
                    "tags": ["Chats"],
                    "summary": "Resume a paused, restart-interrupted, or exited run",
                    "description": "Sends agent.prompt Continue and restores the chat to active. Exited/killed agents are relaunched from their saved resume command first, and the previous exit cause is included in the Continue prompt. After an external restart, active agents are detected as interrupted and resumed automatically; manual resume remains available if automatic resume could not complete or was paused after repeated crashes.",
                    "parameters": [{ "$ref": "#/components/parameters/ChatId" }],
                    "responses": {
                        "200": { "description": "Resumed", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" },
                        "409": { "$ref": "#/components/responses/Conflict" }
                    }
                }
            },
            "/api/chats/{id}/cancel": {
                "post": {
                    "tags": ["Chats"],
                    "summary": "Cancel and clear the prompt queue (Esc, Ctrl+C)",
                    "parameters": [{ "$ref": "#/components/parameters/ChatId" }],
                    "responses": {
                        "200": { "description": "Cancelled", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/chats/{id}/keys": {
                "post": {
                    "tags": ["Chats"],
                    "summary": "Send raw keys to a blocked agent",
                    "parameters": [{ "$ref": "#/components/parameters/ChatId" }],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "required": ["keys"],
                                    "properties": {
                                        "keys": {
                                            "type": "array",
                                            "maxItems": 16,
                                            "items": { "type": "string" }
                                        }
                                    }
                                },
                                "example": { "keys": ["enter"] }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Keys sent", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "400": { "$ref": "#/components/responses/BadRequest" }
                    }
                }
            },
            "/api/chats/{id}/terminal": {
                "get": {
                    "tags": ["Chats"],
                    "summary": "Read pane terminal output",
                    "parameters": [
                        { "$ref": "#/components/parameters/ChatId" },
                        { "name": "lines", "in": "query", "schema": { "type": "integer", "default": 120 } },
                        {
                            "name": "source",
                            "in": "query",
                            "schema": { "type": "string", "enum": ["visible", "recent", "recent_unwrapped", "detection"], "default": "recent_unwrapped" }
                        }
                    ],
                    "responses": {
                        "200": { "description": "Terminal text", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/chats/{id}/attachments/{group}/{index}": {
                "get": {
                    "tags": ["Messages & media"],
                    "summary": "Fetch an uploaded image attachment",
                    "parameters": [
                        { "$ref": "#/components/parameters/ChatId" },
                        { "name": "group", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "index", "in": "path", "required": true, "schema": { "type": "integer" } }
                    ],
                    "responses": {
                        "200": {
                            "description": "Image bytes",
                            "content": { "image/*": { "schema": { "type": "string", "format": "binary" } } }
                        },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/chats/{id}/files": {
                "get": {
                    "tags": ["Messages & media"],
                    "summary": "List files in a session's workspace directory",
                    "parameters": [
                        { "$ref": "#/components/parameters/ChatId" },
                        {
                            "name": "path",
                            "in": "query",
                            "schema": { "type": "string" },
                            "description": "Folder path relative to the session working directory (default: root)"
                        }
                    ],
                    "responses": {
                        "200": {
                            "description": "Directory listing with path-relative entries, sizes, and modified timestamps",
                            "content": { "application/json": { "schema": { "type": "object" } } }
                        },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/chats/{id}/files/content": {
                "get": {
                    "tags": ["Messages & media"],
                    "summary": "View a workspace file inline (open in a new tab)",
                    "parameters": [
                        { "$ref": "#/components/parameters/ChatId" },
                        { "name": "path", "in": "query", "required": true, "schema": { "type": "string" }, "description": "File path relative to the session working directory" }
                    ],
                    "responses": {
                        "200": {
                            "description": "File bytes served inline with a safe content type",
                            "content": { "*/*": { "schema": { "type": "string", "format": "binary" } } }
                        },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/chats/{id}/files/download": {
                "get": {
                    "tags": ["Messages & media"],
                    "summary": "Download one file from the session workspace",
                    "parameters": [
                        { "$ref": "#/components/parameters/ChatId" },
                        { "name": "path", "in": "query", "required": true, "schema": { "type": "string" }, "description": "File path relative to the session working directory" }
                    ],
                    "responses": {
                        "200": {
                            "description": "File bytes as an attachment",
                            "content": { "application/octet-stream": { "schema": { "type": "string", "format": "binary" } } }
                        },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/chats/{id}/files/archive": {
                "get": {
                    "tags": ["Messages & media"],
                    "summary": "Download a folder from the session workspace as a zip archive",
                    "parameters": [
                        { "$ref": "#/components/parameters/ChatId" },
                        { "name": "path", "in": "query", "schema": { "type": "string" }, "description": "Folder path relative to the session working directory (default: root)" }
                    ],
                    "responses": {
                        "200": {
                            "description": "Zip archive attachment",
                            "content": { "application/zip": { "schema": { "type": "string", "format": "binary" } } }
                        },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/chats/{id}/workspace-image": {
                "get": {
                    "tags": ["Messages & media"],
                    "summary": "Fetch an image from inside /workspace",
                    "parameters": [
                        { "$ref": "#/components/parameters/ChatId" },
                        { "name": "path", "in": "query", "required": true, "schema": { "type": "string" }, "description": "Absolute /workspace/... or relative workspace image path" }
                    ],
                    "responses": {
                        "200": {
                            "description": "Image bytes",
                            "content": { "image/*": { "schema": { "type": "string", "format": "binary" } } }
                        },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/chats/{id}/network": {
                "get": {
                    "tags": ["Network"],
                    "summary": "Get a chat's network policy and proxy activity",
                    "parameters": [{ "$ref": "#/components/parameters/ChatId" }],
                    "responses": {
                        "200": { "description": "Policy + filtered access log", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                },
                "put": {
                    "tags": ["Network"],
                    "summary": "Update a chat's live network policy",
                    "parameters": [{ "$ref": "#/components/parameters/ChatId" }],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/NetworkPolicy" },
                                "example": { "mode": "allowlist", "allow": ["github.com", "*.npmjs.org"] }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Updated policy", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/network/log": {
                "get": {
                    "tags": ["Network"],
                    "summary": "Recent proxy access decisions",
                    "parameters": [
                        { "name": "chat_id", "in": "query", "schema": { "type": "string" } },
                        { "name": "limit", "in": "query", "schema": { "type": "integer", "minimum": 1, "maximum": 500, "default": 100 } }
                    ],
                    "responses": {
                        "200": { "description": "Access log entries", "content": { "application/json": { "schema": { "type": "object" } } } }
                    }
                }
            },
            "/api/teams": {
                "get": {
                    "tags": ["Teams"],
                    "summary": "List teams with members, roles, and statuses",
                    "parameters": [
                        { "name": "workspace_id", "in": "query", "schema": { "type": "string" } },
                        { "name": "q", "in": "query", "schema": { "type": "string" } }
                    ],
                    "responses": {
                        "200": { "description": "Teams", "content": { "application/json": { "schema": { "type": "object" } } } }
                    }
                },
                "post": {
                    "tags": ["Teams"],
                    "summary": "Create a multi-agent team session",
                    "description": "Allocates one workspace and one tab/pane per agent (2-16 agents, exactly one master).",
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/CreateTeamRequest" },
                                "example": {
                                    "name": "Ship landing page",
                                    "workspace_label": "Landing page",
                                    "cwd": "/workspace",
                                    "network": { "mode": "allowlist", "allow": ["github.com"] },
                                    "skills": ["code-review"],
                                    "skill_tools": [],
                                    "allow_skill_tools": false,
                                    "agents": [
                                        { "title": "Lead", "agent_name": "lead", "is_master": true, "system_prompt": "Coordinate the team." },
                                        { "title": "Frontend", "agent_name": "frontend", "system_prompt": "Own UI files." }
                                    ]
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Created team", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "503": { "$ref": "#/components/responses/ServiceUnavailable" }
                    }
                }
            },
            "/api/teams/plan": {
                "post": {
                    "tags": ["Teams"],
                    "summary": "Draft a team configuration with the LLM planner",
                    "description": "Uses the configured LLM to propose a team (name, roles, prompts, network policy, skills, and skill-tool policy) for a task. Returns an editable proposal; it does not create agents.",
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": { "$ref": "#/components/schemas/PlanTeamRequest" },
                                "example": {
                                    "task": "Build a responsive landing page and test it on mobile",
                                    "max_agents": 4
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": {
                            "description": "Team proposal",
                            "content": { "application/json": { "schema": { "type": "object" } } }
                        },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "502": { "description": "LLM planner failed or returned invalid JSON", "content": { "application/json": { "schema": { "type": "object" } } } }
                    }
                }
            },
            "/api/teams/{id}": {
                "get": {
                    "tags": ["Teams"],
                    "summary": "Get a team's config and members",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }
                    ],
                    "responses": {
                        "200": { "description": "Team config", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                },
                "patch": {
                    "tags": ["Teams"],
                    "summary": "Edit team settings",
                    "description": "Updates the team name, provider/model/cwd defaults, network policy, skills, per-skill tool execution ids, execution limits, and existing member titles/prompts/master role. Member rows can be matched by chat_id (preferred), agent_name, or title.",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }
                    ],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "properties": {
                                        "name": { "type": "string" },
                                        "provider": { "type": "string" },
                                        "model": { "type": "string" },
                                        "cwd": { "type": "string" },
                                        "prompt": { "type": "string", "maxLength": 4000, "description": "Team-wizard task prompt; empty string clears it" },
                                        "network": { "$ref": "#/components/schemas/NetworkPolicy" },
                                        "skills": { "type": "array", "items": { "type": "string" } },
                                        "skill_tools": { "type": "array", "items": { "type": "string" } },
                                        "allow_skill_tools": { "type": "boolean" },
                                        "max_spawned_agents": { "type": "integer", "minimum": 0, "maximum": 16, "description": "0 disables leader agent management; >0 enables team-management skill for the master and caps live leader-spawned agents." },
                                        "limits": { "$ref": "#/components/schemas/ExecutionLimits" },
                                        "agents": {
                                            "type": "array",
                                            "items": {
                                                "type": "object",
                                                "properties": {
                                                    "chat_id": { "type": "string" },
                                                    "title": { "type": "string" },
                                                    "agent_name": { "type": "string" },
                                                    "system_prompt": { "type": "string" },
                                                    "is_master": { "type": "boolean" },
                                                    "provider": { "type": "string" },
                                                    "model": { "type": "string" },
                                                    "skills": { "type": "array", "items": { "type": "string" } },
                                                    "skill_tools": { "type": "array", "items": { "type": "string" } },
                                                    "allow_skill_tools": { "type": "boolean" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Updated team", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/teams/{id}/usage": {
                "get": {
                    "tags": ["Teams"],
                    "summary": "Team-scoped token usage analytics",
                    "description": "Aggregates token usage only for agents belonging to this team; includes the same totals, agents, series, and events shape as workspace usage.",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "from_ms", "in": "query", "schema": { "type": "integer" } },
                        { "name": "to_ms", "in": "query", "schema": { "type": "integer" } },
                        { "name": "bucket_ms", "in": "query", "schema": { "type": "integer" } }
                    ],
                    "responses": {
                        "200": { "description": "Team usage totals, agents, series, and events", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/teams/{id}/pause": {
                "post": {
                    "tags": ["Teams"],
                    "summary": "Pause every agent in a team (Esc)",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }
                    ],
                    "responses": {
                        "200": { "description": "Paused", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" },
                        "503": { "$ref": "#/components/responses/ServiceUnavailable" }
                    }
                }
            },
            "/api/teams/{id}/resume": {
                "post": {
                    "tags": ["Teams"],
                    "summary": "Resume paused, restart-interrupted, or exited agents in a team",
                    "description": "Resumes team agents marked interrupted, stopped idle agents with a session, and exited/killed agents (relaunching them with their exit cause before sending Continue), and restores them to active.",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }
                    ],
                    "responses": {
                        "200": { "description": "Resumed", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" },
                        "409": { "$ref": "#/components/responses/Conflict" },
                        "503": { "$ref": "#/components/responses/ServiceUnavailable" }
                    }
                }
            },
            "/api/teams/{id}/agents": {
                "post": {
                    "tags": ["Teams"],
                    "summary": "Add an agent to a running team",
                    "description": "Creates a tab/pane in the team workspace, starts a Pi agent with the team's shared token, network policy, and updated roster context. The new agent joins as a member (2-16 total members).",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }
                    ],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "required": ["title"],
                                    "properties": {
                                        "title": { "type": "string", "maxLength": 80 },
                                        "agent_name": { "type": "string", "maxLength": 32 },
                                        "system_prompt": { "type": "string" },
                                        "provider": { "type": "string" },
                                        "model": { "type": "string" },
                                        "skills": { "type": "array", "items": { "type": "string" } },
                                        "skill_tools": { "type": "array", "items": { "type": "string" } },
                                        "allow_skill_tools": { "type": "boolean", "default": false }
                                    }
                                },
                                "example": {
                                    "title": "Reviewer",
                                    "agent_name": "reviewer",
                                    "system_prompt": "Review changes and report issues to the master.",
                                    "skills": ["code-review"]
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Added agent", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "404": { "$ref": "#/components/responses/NotFound" },
                        "503": { "$ref": "#/components/responses/ServiceUnavailable" }
                    }
                }
            },
            "/api/teams/{id}/agents/{chat_id}": {
                "delete": {
                    "tags": ["Teams"],
                    "summary": "Remove an agent from a running team",
                    "description": "Closes the agent's tab/pane and removes it from the team while keeping teammates running. If the removed agent was the master, another remaining member is promoted. The last agent cannot be removed; close the chat/team instead.",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "chat_id", "in": "path", "required": true, "schema": { "type": "string" } }
                    ],
                    "responses": {
                        "200": { "description": "Removed agent (includes promoted member when applicable)", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "400": { "$ref": "#/components/responses/BadRequest" },
                        "404": { "$ref": "#/components/responses/NotFound" },
                        "503": { "$ref": "#/components/responses/ServiceUnavailable" }
                    }
                }
            },
            "/api/team/roster": {
                "get": {
                    "tags": ["Teams"],
                    "summary": "Team roster (agent-authenticated)",
                    "description": "Called by agents with their per-member STORMO_TEAM_TOKEN; the caller identity is derived from the token and `from` is optional and verified.",
                    "parameters": [
                        { "name": "X-Team-Token", "in": "header", "required": true, "schema": { "type": "string" } }
                    ],
                    "responses": {
                        "200": { "description": "Roster", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "401": { "description": "Missing/invalid team token", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } } }
                    }
                }
            },
            "/api/team/message": {
                "post": {
                    "tags": ["Teams"],
                    "summary": "Send a team message (agent-authenticated)",
                    "parameters": [
                        { "name": "X-Team-Token", "in": "header", "required": true, "schema": { "type": "string" } }
                    ],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "required": ["from", "to", "text"],
                                    "properties": {
                                        "from": { "type": "string" },
                                        "to": { "type": "string", "description": "Teammate agent_name/title/pane id, master, or * for broadcast" },
                                        "text": { "type": "string" }
                                    }
                                },
                                "example": { "from": "lead", "to": "frontend", "text": "Please share the current status." }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Delivery report", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "401": { "description": "Missing/invalid team token", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } } },
                        "403": { "description": "Unknown sender", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/team/agents": {
                "post": {
                    "tags": ["Teams"],
                    "summary": "Spawn an agent as the team leader (agent-authenticated)",
                    "description": "Leader/master only. Requires the team-management skill and a positive max_spawned_agents limit. Creates a new team member that inherits team defaults (workspace, network, limits, model defaults, skills, skill-tool policy) unless overridden. The new agent is marked spawned_by and consumes one slot of the leader's spawn budget.",
                    "parameters": [
                        { "name": "X-Team-Token", "in": "header", "required": true, "schema": { "type": "string" } }
                    ],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "required": ["from", "title"],
                                    "properties": {
                                        "from": { "type": "string", "description": "Agent name of the current team master/leader" },
                                        "title": { "type": "string", "maxLength": 80 },
                                        "agent_name": { "type": "string", "maxLength": 32 },
                                        "system_prompt": { "type": "string" },
                                        "provider": { "type": "string" },
                                        "model": { "type": "string" },
                                        "model_options": { "$ref": "#/components/schemas/ModelOptions" },
                                        "skills": { "type": "array", "items": { "type": "string" }, "description": "Omit to inherit team skills; [] means no skills" },
                                        "skill_tools": { "type": "array", "items": { "type": "string" } },
                                        "allow_skill_tools": { "type": "boolean" }
                                    }
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Spawned agent with budget info", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "401": { "description": "Missing/invalid team token", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } } },
                        "403": { "description": "Caller is not the master or management is not enabled", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } } },
                        "409": { "description": "Spawn limit reached or name conflict", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } } },
                        "400": { "$ref": "#/components/responses/BadRequest" }
                    }
                }
            },
            "/api/team/agents/{target}/action": {
                "post": {
                    "tags": ["Teams"],
                    "summary": "Interrupt, pause, stop, resume, or remove a leader-spawned agent (agent-authenticated)",
                    "description": "Leader/master only. Only agents with spawned_by set (created through POST /api/team/agents) can be managed; the current master cannot manage itself.",
                    "parameters": [
                        { "name": "X-Team-Token", "in": "header", "required": true, "schema": { "type": "string" } },
                        { "name": "target", "in": "path", "required": true, "schema": { "type": "string" }, "description": "Agent name, title, or chat/pane id" }
                    ],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "required": ["from", "action"],
                                    "properties": {
                                        "from": { "type": "string" },
                                        "action": { "type": "string", "enum": ["interrupt", "pause", "stop", "resume", "remove"] }
                                    }
                                }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Action result", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "401": { "description": "Missing/invalid team token", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } } },
                        "403": { "description": "Not the master, management disabled, or agent was not spawned by the leader", "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" },
                        "400": { "$ref": "#/components/responses/BadRequest" }
                    }
                }
            },
            "/api/workspaces": {
                "get": {
                    "tags": ["Workspaces"],
                    "summary": "List workspaces from the current snapshot",
                    "responses": {
                        "200": { "description": "Workspaces (including archived flag)", "content": { "application/json": { "schema": { "type": "object" } } } }
                    }
                }
            },
            "/api/workspaces/{id}": {
                "delete": {
                    "tags": ["Workspaces"],
                    "summary": "Close a workspace and clean up metadata",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "responses": {
                        "200": { "description": "Closed", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/workspaces/{id}/usage": {
                "get": {
                    "tags": ["Workspaces"],
                    "summary": "Workspace token usage analytics",
                    "description": "Aggregates token usage for every agent in the workspace, plus separate per-team and standalone breakdowns so workspace, team, and agent scopes can be inspected independently.",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "from_ms", "in": "query", "schema": { "type": "integer" } },
                        { "name": "to_ms", "in": "query", "schema": { "type": "integer" } },
                        { "name": "bucket_ms", "in": "query", "schema": { "type": "integer" } }
                    ],
                    "responses": {
                        "200": { "description": "Usage totals, agents, series, and events", "content": { "application/json": { "schema": { "type": "object" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/workspaces/{id}/export": {
                "get": {
                    "tags": ["Workspaces"],
                    "summary": "Export all agent conversations",
                    "parameters": [
                        { "name": "id", "in": "path", "required": true, "schema": { "type": "string" } },
                        { "name": "format", "in": "query", "schema": { "type": "string", "enum": ["md", "json"], "default": "md" } }
                    ],
                    "responses": {
                        "200": { "description": "Markdown or JSON attachment", "content": { "application/octet-stream": { "schema": { "type": "string", "format": "binary" } } } },
                        "404": { "$ref": "#/components/responses/NotFound" }
                    }
                }
            },
            "/api/workspaces/{id}/archive": {
                "post": {
                    "tags": ["Workspaces"],
                    "summary": "Archive or unarchive a workspace",
                    "parameters": [{ "name": "id", "in": "path", "required": true, "schema": { "type": "string" } }],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {
                                    "type": "object",
                                    "required": ["archived"],
                                    "properties": { "archived": { "type": "boolean" } }
                                },
                                "example": { "archived": true }
                            }
                        }
                    },
                    "responses": {
                        "200": { "description": "Updated", "content": { "application/json": { "schema": { "type": "object" } } } }
                    }
                }
            }
        },
        "components": {
            "parameters": {
                "ChatId": {
                    "name": "id",
                    "in": "path",
                    "required": true,
                    "schema": { "type": "string" },
                    "description": "Roost pane/chat id, e.g. w1:p1"
                },
                "Id": {
                    "name": "id",
                    "in": "path",
                    "required": true,
                    "schema": { "type": "string" }
                }
            },
            "responses": {
                "BadRequest": {
                    "description": "Invalid request",
                    "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } }
                },
                "Conflict": {
                    "description": "Conflict (agent blocked/name conflict/already exists)",
                    "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } }
                },
                "NotFound": {
                    "description": "Resource not found",
                    "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } }
                },
                "ServiceUnavailable": {
                    "description": "Roost unavailable",
                    "content": { "application/json": { "schema": { "$ref": "#/components/schemas/Error" } } }
                }
            },
            "schemas": {
                "Error": {
                    "type": "object",
                    "properties": {
                        "error": {
                            "type": "object",
                            "properties": {
                                "code": { "type": "string" },
                                "message": { "type": "string" }
                            }
                        }
                    }
                },
                "NetworkPolicy": {
                    "type": "object",
                    "required": ["mode"],
                    "properties": {
                        "mode": { "type": "string", "enum": ["none", "allowlist", "unrestricted"] },
                        "allow": { "type": "array", "items": { "type": "string" }, "example": ["github.com", "*.npmjs.org"] }
                    }
                },
                "Skill": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "name": { "type": "string" },
                        "description": { "type": "string" },
                        "path": { "type": "string" },
                        "source": { "type": "string", "enum": ["library", "session"] },
                        "session_only": { "type": "boolean" }
                    }
                },
                "CreateSkillRequest": {
                    "type": "object",
                    "required": ["name", "description"],
                    "properties": {
                        "name": { "type": "string", "description": "Skill name; folder is slugified" },
                        "id": { "type": "string", "description": "Alias for name" },
                        "description": { "type": "string", "description": "What the skill does and when to use it" },
                        "content": { "type": "string", "description": "Markdown body (frontmatter is generated unless content starts with ---)" },
                        "body": { "type": "string", "description": "Alias for content" },
                        "overwrite": { "type": "boolean", "default": false }
                    }
                },
                "Settings": {
                    "type": "object",
                    "properties": {
                        "defaults": {
                            "type": "object",
                            "properties": {
                                "provider": { "type": "string" },
                                "model": { "type": "string" },
                                "model_options": { "$ref": "#/components/schemas/ModelOptions" },
                                "cwd": { "type": "string" },
                                "network_policy": { "type": "string" },
                                "network_allow": { "type": "array", "items": { "type": "string" } }
                            }
                        },
                        "overrides": { "type": "object" },
                        "skills_dir": { "type": "string" },
                        "user_skills_dir": { "type": "string" }
                    }
                },
                "ModelOptions": {
                    "type": "object",
                    "properties": {
                        "thinking_level": { "type": "string", "enum": ["off", "minimal", "low", "medium", "high", "xhigh", "max"] },
                        "context_window": { "type": "integer" },
                        "max_tokens": { "type": "integer" },
                        "reasoning": { "type": "boolean" },
                        "supports_images": { "type": "boolean" },
                        "temperature": { "type": "number" },
                        "top_p": { "type": "number" },
                        "sampling_params": { "type": "object" },
                        "compat": { "type": "object" },
                        "extra": { "type": "object" }
                    }
                },
                "ProviderModel": {
                    "type": "object",
                    "description": "A model entry. Multiple entries may share the same upstream id when they have different names/options, enabling reusable named configurations of the same model.",
                    "required": ["id"],
                    "properties": {
                        "id": { "type": "string", "description": "Upstream model ID sent to the provider/Pi." },
                        "name": { "type": "string", "nullable": true, "description": "Display/configuration name. Use a distinct name to define another configuration for the same id." },
                        "options": { "$ref": "#/components/schemas/ModelOptions" }
                    }
                },
                "ProviderTemplate": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "name": { "type": "string" },
                        "provider": { "type": "string", "description": "Pi provider ID: ollama, openai, amazon-bedrock, ..." },
                        "api": { "type": "string" },
                        "base_url": { "type": "string", "nullable": true },
                        "api_key": { "type": "string", "nullable": true },
                        "via_relay": { "type": "boolean", "nullable": true },
                        "headers": { "type": "object", "additionalProperties": { "type": "string" } },
                        "env": { "type": "object", "additionalProperties": { "type": "string" } },
                        "compat": { "type": "object", "nullable": true },
                        "models": { "type": "array", "items": { "$ref": "#/components/schemas/ProviderModel" } }
                    },
                    "additionalProperties": true,
                    "description": "Reusable provider connection and model catalogue. Seeded/merged from PROVIDERS_CONFIG_FILE (config/providers.json, supports ${VAR} / ${VAR:-fallback}) and editable via /api/providers."
                },
                "SettingsUpdateRequest": {
                    "type": "object",
                    "properties": {
                        "defaults": {
                            "type": "object",
                            "properties": {
                                "provider": { "type": "string" },
                                "model": { "type": "string" },
                                "cwd": { "type": "string" },
                                "network_policy": { "type": "string", "enum": ["none", "allowlist", "unrestricted"] },
                                "network_allow": { "type": "array", "items": { "type": "string" } }
                            }
                        }
                    }
                },
                "ExecutionLimits": {
                    "type": "object",
                    "description": "Optional execution budgets. Every field is unset/off by default; zero or null also disables a field. For teams, limits apply to each agent.",
                    "properties": {
                        "max_execution_secs": { "type": "integer", "minimum": 1, "nullable": true, "description": "Maximum active execution time in seconds (idle and paused time do not count)." },
                        "max_input_tokens": { "type": "integer", "minimum": 1, "nullable": true, "description": "Maximum cumulative input tokens reported by Pi usage records." },
                        "max_output_tokens": { "type": "integer", "minimum": 1, "nullable": true, "description": "Maximum cumulative output tokens reported by Pi usage records." }
                    }
                },
                "LimitHit": {
                    "type": "object",
                    "properties": {
                        "kind": { "type": "string", "enum": ["execution_time", "input_tokens", "output_tokens"] },
                        "limit": { "type": "integer" },
                        "observed": { "type": "integer" },
                        "triggered_at": { "type": "integer" }
                    }
                },
                "CreateTemplateRequest": {
                    "type": "object",
                    "required": ["name", "kind", "data"],
                    "properties": {
                        "name": { "type": "string", "maxLength": 80 },
                        "kind": { "type": "string", "enum": ["chat", "team"] },
                        "data": { "type": "object" }
                    }
                },
                "CreateChatRequest": {
                    "type": "object",
                    "properties": {
                        "title": { "type": "string" },
                        "name": { "type": "string" },
                        "agent_name": { "type": "string" },
                        "workspace_id": { "type": "string", "description": "Omit or __new__ for a new workspace" },
                        "workspace_label": { "type": "string" },
                        "cwd": { "type": "string" },
                        "provider": { "type": "string" },
                        "model": { "type": "string" },
                        "system_prompt": { "type": "string" },
                        "skills": { "type": "array", "items": { "type": "string" }, "description": "Omitted/[] means no skills" },
                        "skill_tools": { "type": "array", "items": { "type": "string" }, "description": "Selected skill ids whose bundled binaries/scripts may execute" },
                        "allow_skill_tools": { "type": "boolean", "default": false },
                        "network": { "$ref": "#/components/schemas/NetworkPolicy" },
                        "network_policy": { "type": "string" },
                        "network_allow": { "type": "array", "items": { "type": "string" } },
                        "limits": { "$ref": "#/components/schemas/ExecutionLimits" }
                    }
                },
                "PlanTeamRequest": {
                    "type": "object",
                    "required": ["task"],
                    "properties": {
                        "task": { "type": "string", "maxLength": 4000 },
                        "max_agents": { "type": "integer", "minimum": 2, "maximum": 16, "default": 4 },
                        "provider": { "type": "string" },
                        "model": { "type": "string" },
                        "model_options": { "$ref": "#/components/schemas/ModelOptions" },
                        "network": { "$ref": "#/components/schemas/NetworkPolicy" }
                    }
                },
                "CreateTeamRequest": {
                    "type": "object",
                    "required": ["agents"],
                    "properties": {
                        "name": { "type": "string" },
                        "title": { "type": "string" },
                        "workspace_id": { "type": "string" },
                        "workspace_label": { "type": "string" },
                        "cwd": { "type": "string" },
                        "prompt": { "type": "string", "maxLength": 4000, "description": "Original team-wizard task prompt, retained for editing and duplication" },
                        "provider": { "type": "string" },
                        "model": { "type": "string" },
                        "model_options": { "$ref": "#/components/schemas/ModelOptions" },
                        "network": { "$ref": "#/components/schemas/NetworkPolicy" },
                        "network_policy": { "type": "string" },
                        "network_allow": { "type": "array", "items": { "type": "string" } },
                        "skills": { "type": "array", "items": { "type": "string" } },
                        "skill_tools": { "type": "array", "items": { "type": "string" }, "description": "Selected skill ids whose bundled binaries/scripts may execute" },
                        "allow_skill_tools": { "type": "boolean", "default": false },
                        "max_spawned_agents": { "type": "integer", "minimum": 0, "maximum": 16, "default": 0, "description": "When > 0, enables the team-management skill for the master/leader and caps how many extra agents it may spawn and manage at once." },
                        "limits": { "$ref": "#/components/schemas/ExecutionLimits" },
                        "agents": {
                            "type": "array",
                            "minItems": 2,
                            "maxItems": 16,
                            "items": {
                                "type": "object",
                                "properties": {
                                    "title": { "type": "string" },
                                    "name": { "type": "string" },
                                    "agent_name": { "type": "string" },
                                    "system_prompt": { "type": "string" },
                                    "is_master": { "type": "boolean" },
                                    "master": { "type": "boolean" },
                                    "provider": { "type": "string" },
                                    "model": { "type": "string" },
                                    "model_options": { "$ref": "#/components/schemas/ModelOptions" },
                                    "skills": { "type": "array", "items": { "type": "string" } },
                                    "skill_tools": { "type": "array", "items": { "type": "string" } },
                                    "allow_skill_tools": { "type": "boolean" }
                                }
                            }
                        }
                    }
                },
                "ChatView": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "pane_id": { "type": "string" },
                        "workspace_id": { "type": "string" },
                        "title": { "type": "string" },
                        "agent_name": { "type": "string", "nullable": true },
                        "status": { "type": "string" },
                        "status_label": { "type": "string" },
                        "exit_reason": { "type": "string", "nullable": true, "description": "Cause reported when the agent process stopped (signal/OOM/exit status)" },
                        "exit_output": { "type": "string", "nullable": true, "description": "Tail of terminal output captured at exit" },
                        "exit_unexpected": { "type": "boolean", "description": "Process exited with a signal or non-zero status" },
                        "restart_blocked": { "type": "boolean", "description": "Automatic restarts were paused after repeated exits in a short window" },
                        "message_revision": { "type": "string" },
                        "message_count": { "type": "integer" },
                        "preview": { "type": "string" },
                        "model": { "type": "string", "nullable": true },
                        "provider": { "type": "string", "nullable": true },
                        "system_prompt": { "type": "string", "nullable": true },
                        "skills": { "type": "array", "items": { "type": "string" } },
                        "skill_tools": { "type": "array", "items": { "type": "string" } },
                        "allow_skill_tools": { "type": "boolean" },
                        "network": { "$ref": "#/components/schemas/NetworkPolicy" },
                        "limits": { "$ref": "#/components/schemas/ExecutionLimits" },
                        "execution_ms": { "type": "integer" },
                        "active_since": { "type": "integer", "nullable": true },
                        "input_tokens": { "type": "integer" },
                        "output_tokens": { "type": "integer" },
                        "limit_hit": { "allOf": [{ "$ref": "#/components/schemas/LimitHit" }, { "nullable": true }] },
                        "team_id": { "type": "string", "nullable": true },
                        "team_role": { "type": "string", "nullable": true }
                    },
                    "additionalProperties": true
                },
                "ChatMessage": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "role": { "type": "string", "enum": ["user", "assistant", "tool", "system"] },
                        "timestamp": { "type": "string" },
                        "timestamp_ms": { "type": "integer" },
                        "text": { "type": "string" },
                        "thinking": { "type": "string" },
                        "tool_calls": { "type": "array", "items": { "type": "object" } },
                        "images": { "type": "array", "items": { "type": "object" } },
                        "model": { "type": "string" },
                        "usage": { "type": "string" },
                        "stop_reason": { "type": "string" }
                    }
                },
                "ChatMessages": {
                    "type": "object",
                    "properties": {
                        "chat_id": { "type": "string" },
                        "messages": { "type": "array", "items": { "$ref": "#/components/schemas/ChatMessage" } },
                        "offset": { "type": "integer" },
                        "message_revision": { "type": "string" },
                        "message_count": { "type": "integer" },
                        "summary": { "type": "object" },
                        "has_session": { "type": "boolean" },
                        "status": { "type": "string" },
                        "status_label": { "type": "string" },
                        "title": { "type": "string" }
                    }
                },
                "SendMessageRequest": {
                    "type": "object",
                    "properties": {
                        "text": { "type": "string" },
                        "attachments": {
                            "type": "array",
                            "maxItems": 8,
                            "description": "Up to 8 images, max 10 MB decoded each (PNG/JPEG/GIF/WebP/BMP/AVIF)",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "filename": { "type": "string" },
                                    "mime_type": { "type": "string" },
                                    "data_base64": { "type": "string" }
                                }
                            }
                        }
                    }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_describes_core_endpoints() {
        let value = spec();
        assert_eq!(value["openapi"], "3.0.3");
        let paths = value["paths"].as_object().unwrap();
        for path in [
            "/api/chats",
            "/api/chats/{id}/events",
            "/api/chats/{id}/messages",
            "/api/chats/{id}/usage",
            "/api/chats/{id}/pause",
            "/api/chats/{id}/resume",
            "/api/teams",
            "/api/teams/plan",
            "/api/teams/{id}/usage",
            "/api/teams/{id}/pause",
            "/api/teams/{id}/resume",
            "/api/teams/{id}/agents",
            "/api/teams/{id}/agents/{chat_id}",
            "/api/team/agents",
            "/api/team/agents/{target}/action",
            "/api/skills",
            "/api/chats/{id}/network",
            "/api/chats/{id}/files",
            "/api/chats/{id}/files/content",
            "/api/chats/{id}/files/download",
            "/api/chats/{id}/files/archive",
            "/api/workspaces/{id}/export",
        ] {
            assert!(paths.contains_key(path), "missing OpenAPI path {path}");
        }
        assert!(serde_json::to_string(&value).is_ok());
    }
}
