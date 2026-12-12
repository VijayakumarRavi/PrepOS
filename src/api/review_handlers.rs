use crate::app_state::AppState;
use crate::auth::middleware::{require_admin, require_auth};
use crate::domain::review_service::{
    CreateReviewRequest, ModerateReviewRequest, ReplyReviewRequest, ReportReviewRequest,
    ReviewService,
};
use crate::error::AppError;
use crate::http_utils::{
    finish_result, json_created, json_ok, parse_json_body, parse_uuid_param, query_map,
    read_uploaded_image, with_header,
};
use serde_json::json;
use uuid::Uuid;
use worker::{Request, Response, Result as WorkerResult, RouteContext};

pub async fn list_public_reviews(
    req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let q = query_map(&req);
            let menu_item_id = q
                .get("menu_item_id")
                .filter(|v| !v.is_empty())
                .map(|v| Uuid::parse_str(v))
                .transpose()
                .map_err(|_| AppError::BadRequest("Invalid menu_item_id UUID".into()))?;
            let res = ReviewService::list_public(&ctx.data, menu_item_id).await?;
            let resp = json_ok(&res)?;
            Ok(with_header(
                resp,
                "Cache-Control",
                "public, max-age=20, s-maxage=30",
            )?)
        }
        .await,
    )
}

pub async fn create_review(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let body: CreateReviewRequest = parse_json_body(&mut req).await?;
            let review = ReviewService::create_review(&ctx.data, auth.user_id, body).await?;
            Ok(json_created(&review)?)
        }
        .await,
    )
}

pub async fn upload_review_image(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "review")?;
            let bytes = read_uploaded_image(&mut req, &["image", "file"]).await?;
            let review = ReviewService::attach_image(&ctx.data, auth.user_id, id, &bytes).await?;
            Ok(json_ok(&review)?)
        }
        .await,
    )
}

pub async fn report_review(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "review")?;
            let body: ReportReviewRequest = parse_json_body(&mut req).await?;
            ReviewService::report_review(&ctx.data, auth.user_id, id, &body.reason).await?;
            Ok(json_ok(
                &json!({ "message": "Review reported for moderation" }),
            )?)
        }
        .await,
    )
}

pub async fn list_admin_reviews(
    req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _admin = require_admin(&ctx.data, &req).await?;
            let reviews = ReviewService::list_admin(&ctx.data).await?;
            Ok(json_ok(&json!({ "reviews": reviews }))?)
        }
        .await,
    )
}

pub async fn moderate_review(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _admin = require_admin(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "review")?;
            let body: ModerateReviewRequest = parse_json_body(&mut req).await?;
            let review = ReviewService::moderate_admin(&ctx.data, id, body).await?;
            Ok(json_ok(&review)?)
        }
        .await,
    )
}

pub async fn reply_to_review(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _admin = require_admin(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "review")?;
            let body: ReplyReviewRequest = parse_json_body(&mut req).await?;
            let review = ReviewService::reply_admin(&ctx.data, id, &body.reply).await?;
            Ok(json_ok(&review)?)
        }
        .await,
    )
}
