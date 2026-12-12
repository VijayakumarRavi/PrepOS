use crate::domain::models::{
    ChannelBreakdown, DailySalesPoint, Expense, SalesAnalyticsReport, TopDishStat,
};
use crate::error::{AppError, AppResult};
use crate::infra::db::{col, pg_fetch_all, pg_fetch_one, pg_query, pg_query_one, PgClient};
use chrono::{DateTime, NaiveDate, Utc};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct CreateExpenseRequest {
    pub expense_date: NaiveDate,
    pub category: String,
    pub title: String,
    pub amount_cents: i64,
    #[serde(default)]
    pub vendor: String,
    #[serde(default)]
    pub notes: String,
}

pub struct AnalyticsService;

impl AnalyticsService {
    pub async fn get_sales_report(
        db: &PgClient,
        timezone: &str,
        days: i32,
    ) -> AppResult<SalesAnalyticsReport> {
        let earlier_days = days.clamp(1, 365) - 1;
        let clock_row = pg_query_one(
            db,
            r#"
            SELECT ((local_today - $2::INTEGER)::TIMESTAMP AT TIME ZONE $1::TEXT),
                   NOW(), local_today - $2::INTEGER, local_today
            FROM (SELECT (NOW() AT TIME ZONE $1::TEXT)::DATE AS local_today) clock
            "#,
            &[&timezone, &earlier_days],
        )
        .await?;
        let starts_at: DateTime<Utc> = col(&clock_row, 0)?;
        let ends_at: DateTime<Utc> = col(&clock_row, 1)?;
        let starts_on: NaiveDate = col(&clock_row, 2)?;
        let ends_on: NaiveDate = col(&clock_row, 3)?;

        let totals_row = pg_query_one(
            db,
            r#"
            SELECT
                COUNT(*) FILTER (WHERE status != 'cancelled')::BIGINT,
                COUNT(*) FILTER (WHERE status IN ('pending', 'accepted', 'preparing', 'ready', 'out_for_delivery'))::BIGINT,
                COUNT(*) FILTER (WHERE status = 'cancelled')::BIGINT,
                COALESCE(SUM(total_cents) FILTER (WHERE status != 'cancelled'), 0)::BIGINT,
                COALESCE(SUM(net_payout_cents) FILTER (WHERE status != 'cancelled'), 0)::BIGINT,
                COALESCE(SUM(total_cogs_cents) FILTER (WHERE status != 'cancelled'), 0)::BIGINT
            FROM orders
            WHERE created_at >= $1 AND created_at < $2
            "#,
            &[&starts_at, &ends_at],
        )
        .await?;
        let total_orders: i64 = col(&totals_row, 0)?;
        let active_orders: i64 = col(&totals_row, 1)?;
        let cancelled_orders: i64 = col(&totals_row, 2)?;
        let gross_sales_cents: i64 = col(&totals_row, 3)?;
        let net_payout_cents: i64 = col(&totals_row, 4)?;
        let total_cogs_cents: i64 = col(&totals_row, 5)?;

        let exp_row = pg_query_one(
            db,
            r#"
            SELECT COALESCE(SUM(amount_cents), 0)::BIGINT
            FROM expenses
            WHERE expense_date BETWEEN $1 AND $2
            "#,
            &[&starts_on, &ends_on],
        )
        .await?;
        let total_expenses_cents: i64 = col(&exp_row, 0)?;

        let gross_profit_cents = net_payout_cents - total_cogs_cents;
        let true_net_profit_cents = gross_profit_cents - total_expenses_cents;
        let net_margin_pct = if net_payout_cents > 0 {
            ((true_net_profit_cents as f64 / net_payout_cents as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        let average_order_value_cents = if total_orders > 0 {
            gross_sales_cents / total_orders
        } else {
            0
        };

        let channel_rows = pg_query(
            db,
            r#"
            SELECT channel,
                   COUNT(*)::BIGINT,
                   COALESCE(SUM(total_cents), 0)::BIGINT,
                   COALESCE(SUM(net_payout_cents), 0)::BIGINT,
                   COALESCE(SUM(total_cogs_cents), 0)::BIGINT,
                   COALESCE(SUM(net_profit_cents), 0)::BIGINT
            FROM orders
            WHERE status != 'cancelled'
              AND created_at >= $1 AND created_at < $2
            GROUP BY channel
            ORDER BY 3 DESC
            "#,
            &[&starts_at, &ends_at],
        )
        .await?;

        let mut by_channel = Vec::with_capacity(channel_rows.len());
        for r in channel_rows {
            by_channel.push(ChannelBreakdown {
                channel: col(&r, 0)?,
                orders_count: col(&r, 1)?,
                gross_sales_cents: col(&r, 2)?,
                net_payout_cents: col(&r, 3)?,
                cogs_cents: col(&r, 4)?,
                net_profit_cents: col(&r, 5)?,
            });
        }

        let daily_rows = pg_query(
            db,
            r#"
            SELECT TO_CHAR(created_at AT TIME ZONE $3::TEXT, 'YYYY-MM-DD') AS day,
                   COUNT(*)::BIGINT,
                   COALESCE(SUM(total_cents), 0)::BIGINT,
                   COALESCE(SUM(total_cogs_cents), 0)::BIGINT,
                   COALESCE(SUM(net_profit_cents), 0)::BIGINT
            FROM orders
            WHERE status != 'cancelled'
              AND created_at >= $1 AND created_at < $2
            GROUP BY 1
            ORDER BY 1 ASC
            "#,
            &[&starts_at, &ends_at, &timezone],
        )
        .await?;

        let mut daily_series = Vec::with_capacity(daily_rows.len());
        for r in daily_rows {
            daily_series.push(DailySalesPoint {
                date: col(&r, 0)?,
                orders_count: col(&r, 1)?,
                revenue_cents: col(&r, 2)?,
                cogs_cents: col(&r, 3)?,
                profit_cents: col(&r, 4)?,
            });
        }

        let top_rows = pg_query(
            db,
            r#"
            SELECT oi.item_name,
                   COALESCE(SUM(oi.quantity), 0)::BIGINT,
                   COALESCE(SUM(oi.line_total_cents), 0)::BIGINT,
                   COALESCE(SUM(oi.line_cogs_cents), 0)::BIGINT
            FROM order_items oi
            JOIN orders o ON o.id = oi.order_id
            WHERE o.status != 'cancelled'
              AND o.created_at >= $1 AND o.created_at < $2
            GROUP BY oi.item_name
            ORDER BY 2 DESC, 3 DESC
            LIMIT 10
            "#,
            &[&starts_at, &ends_at],
        )
        .await?;

        let mut top_dishes = Vec::with_capacity(top_rows.len());
        for r in top_rows {
            let revenue_cents: i64 = col(&r, 2)?;
            let cogs_cents: i64 = col(&r, 3)?;
            top_dishes.push(TopDishStat {
                item_name: col(&r, 0)?,
                quantity_sold: col(&r, 1)?,
                revenue_cents,
                cogs_cents,
                profit_cents: revenue_cents - cogs_cents,
            });
        }

        Ok(SalesAnalyticsReport {
            total_orders,
            active_orders,
            cancelled_orders,
            gross_sales_cents,
            net_payout_cents,
            total_cogs_cents,
            total_expenses_cents,
            gross_profit_cents,
            true_net_profit_cents,
            net_margin_pct,
            average_order_value_cents,
            by_channel,
            daily_series,
            top_dishes,
        })
    }

    pub async fn list_expenses(db: &PgClient) -> AppResult<Vec<Expense>> {
        pg_fetch_all(
            db,
            r#"
            SELECT id, expense_date, category, title, amount_cents, vendor, notes, created_at
            FROM expenses
            ORDER BY expense_date DESC, created_at DESC
            LIMIT 100
            "#,
            &[],
        )
        .await
    }

    pub async fn create_expense(db: &PgClient, req: CreateExpenseRequest) -> AppResult<Expense> {
        let title = req.title.trim();
        if title.is_empty() || req.amount_cents < 0 {
            return Err(AppError::BadRequest(
                "Expense title and non-negative amount are required".into(),
            ));
        }
        let category = req.category.trim();
        let vendor = req.vendor.trim();
        let notes = req.notes.trim();
        pg_fetch_one(
            db,
            r#"
            INSERT INTO expenses (expense_date, category, title, amount_cents, vendor, notes)
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING id, expense_date, category, title, amount_cents, vendor, notes, created_at
            "#,
            &[
                &req.expense_date,
                &category,
                &title,
                &req.amount_cents,
                &vendor,
                &notes,
            ],
        )
        .await
    }
}
