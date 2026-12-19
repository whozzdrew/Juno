use crate::db::Database;
use crate::error::{AppError, AppResult};
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectRecord {
    pub id: String,
    pub name: String,
    pub description: String,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub workspace_path: Option<String>,
    pub custom_instructions: Option<String>,
    pub default_model_id: Option<String>,
    pub budget_limit_usd: Option<f64>,
    pub archived_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProjectInput {
    pub name: String,
    pub description: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub workspace_path: Option<String>,
    pub custom_instructions: Option<String>,
    pub default_model_id: Option<String>,
    pub budget_limit_usd: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProjectInput {
    pub id: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub workspace_path: Option<String>,
    pub custom_instructions: Option<String>,
    pub default_model_id: Option<String>,
    pub budget_limit_usd: Option<f64>,
    pub archived: Option<bool>,
}

#[derive(Clone)]
pub struct ProjectService {
    db: Database,
}

impl ProjectService {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn list(&self, include_archived: bool) -> AppResult<Vec<ProjectRecord>> {
        let conn = self.db.lock()?;
        let sql = if include_archived {
            "SELECT id, name, description, color, icon, workspace_path, custom_instructions,
                    default_model_id, budget_limit_usd, archived_at, created_at, updated_at
             FROM projects ORDER BY updated_at DESC"
        } else {
            "SELECT id, name, description, color, icon, workspace_path, custom_instructions,
                    default_model_id, budget_limit_usd, archived_at, created_at, updated_at
             FROM projects WHERE archived_at IS NULL ORDER BY updated_at DESC"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], map_project_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get(&self, id: &str) -> AppResult<Option<ProjectRecord>> {
        let conn = self.db.lock()?;
        conn.query_row(
            "SELECT id, name, description, color, icon, workspace_path, custom_instructions,
                    default_model_id, budget_limit_usd, archived_at, created_at, updated_at
             FROM projects WHERE id = ?1",
            params![id],
            map_project_row,
        )
        .optional()
        .map_err(AppError::from)
    }

    pub fn create(&self, input: CreateProjectInput) -> AppResult<ProjectRecord> {
        let name = input.name.trim();
        if name.is_empty() || name.chars().count() > 100 {
            return Err(AppError::validation(
                "Project name must be between 1 and 100 characters",
            ));
        }
        if input
            .budget_limit_usd
            .is_some_and(|v| !v.is_finite() || v < 0.0)
        {
            return Err(AppError::validation(
                "Project budget must be a non-negative finite number",
            ));
        }
        let ws_path = validate_optional_workspace_path(input.workspace_path.as_deref())?;
        let id = Uuid::now_v7().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock()?;
        conn.execute(
            "INSERT INTO projects (
                id, name, description, color, icon, workspace_path, custom_instructions,
                default_model_id, budget_limit_usd, archived_at, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, ?10, ?10)",
            params![
                id,
                name,
                input.description.unwrap_or_default(),
                input.color,
                input.icon,
                ws_path,
                input.custom_instructions,
                input.default_model_id,
                input.budget_limit_usd,
                now,
            ],
        )?;
        drop(conn);
        self.get(&id)?
            .ok_or_else(|| AppError::internal("Created project missing"))
    }

    pub fn update(&self, input: UpdateProjectInput) -> AppResult<ProjectRecord> {
        let existing = self
            .get(&input.id)?
            .ok_or_else(|| AppError::not_found(format!("Project '{}' not found", input.id)))?;

        let name = match input.name {
            Some(ref n) => {
                let t = n.trim();
                if t.is_empty() || t.chars().count() > 100 {
                    return Err(AppError::validation(
                        "Project name must be between 1 and 100 characters",
                    ));
                }
                t.to_owned()
            }
            None => existing.name,
        };
        let budget = match input.budget_limit_usd {
            Some(v) if !v.is_finite() || v < 0.0 => {
                return Err(AppError::validation(
                    "Project budget must be a non-negative finite number",
                ));
            }
            Some(v) => Some(v),
            None => existing.budget_limit_usd,
        };
        let ws_path = match input.workspace_path {
            Some(ref p) => validate_optional_workspace_path(Some(p))?,
            None => existing.workspace_path,
        };
        let now = Utc::now().to_rfc3339();
        let archived_at = match input.archived {
            Some(true) => existing.archived_at.or_else(|| Some(now.clone())),
            Some(false) => None,
            None => existing.archived_at,
        };

        let conn = self.db.lock()?;
        conn.execute(
            "UPDATE projects
             SET name = ?1, description = ?2, color = ?3, icon = ?4, workspace_path = ?5,
                 custom_instructions = ?6, default_model_id = ?7, budget_limit_usd = ?8,
                 archived_at = ?9, updated_at = ?10
             WHERE id = ?11",
            params![
                name,
                input.description.unwrap_or(existing.description),
                input.color.or(existing.color),
                input.icon.or(existing.icon),
                ws_path,
                input.custom_instructions.or(existing.custom_instructions),
                input.default_model_id.or(existing.default_model_id),
                budget,
                archived_at,
                now,
                input.id,
            ],
        )?;
        drop(conn);
        self.get(&input.id)?
            .ok_or_else(|| AppError::internal("Updated project missing"))
    }

    pub fn delete(&self, id: &str) -> AppResult<()> {
        let conn = self.db.lock()?;
        let affected = conn.execute("DELETE FROM projects WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(AppError::not_found(format!("Project '{id}' not found")));
        }
        Ok(())
    }
}

fn validate_optional_workspace_path(raw: Option<&str>) -> AppResult<Option<String>> {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if s.contains('\0') {
        return Err(AppError::validation("Workspace path contains null byte"));
    }
    let path = std::path::Path::new(s);
    if !path.exists() || !path.is_dir() {
        return Err(AppError::validation(format!(
            "Workspace folder '{s}' does not exist or is not a directory"
        )));
    }
    let canonical = std::fs::canonicalize(path)?;
    Ok(Some(canonical.to_string_lossy().into_owned()))
}

fn map_project_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectRecord> {
    Ok(ProjectRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        color: row.get(3)?,
        icon: row.get(4)?,
        workspace_path: row.get(5)?,
        custom_instructions: row.get(6)?,
        default_model_id: row.get(7)?,
        budget_limit_usd: row.get(8)?,
        archived_at: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
    })
}
