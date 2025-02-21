use std::collections::HashMap;

use crate::error::Result;
use crate::models::auth::AuthDriverError;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Json;
use axum::Extension;
use serde::{ Deserialize, Serialize };
use editoast_authz::{
    BuiltinGrant,
    BuiltinPrivilege,
    BuiltinResourceType,
    BuiltinRole,
    SubjectType,
};
use editoast_derive::EditoastError;
use utoipa::{ IntoParams, ToSchema };
use super::{ AuthenticationExt, AuthorizationError };

crate::routes! {
    "/authz" => {
        "/me" => whoami,
        "/me/grants" => current_grants,
        "/grants" => {update_grants, remove_grants,},
        "/grants/{resource_type}"=> get_grant_privileges_for_resource_type,
        "/{resource_type}/{resource_id}"=> subjects_grants_for_resource_id,
    },
    "/subject" => list_subjects,
}

editoast_common::schemas!{
    BuiltinRole, 
    BuiltinGrant, 
    BuiltinPrivilege, 
    BuiltinResourceType, 
    SubjectType,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ResourceTypeParam {
    resource_type: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
struct ResourceIdParam {
    resource_id: i64,
}

#[derive(Serialize, Clone, ToSchema)]
#[cfg_attr(test, derive(Debug, Deserialize, PartialEq))]
struct SubjectWithType {
    r#type: SubjectType,
    id: i64,
    name: String,
}

#[derive(Serialize, ToSchema)]
#[cfg_attr(test, derive(Debug, Deserialize, PartialEq))]
struct WhoamiResponse {
    id: i64,
    name: String,
    roles: Vec<BuiltinRole>,
}

#[derive(Serialize, ToSchema)]
struct ResourceIdGrant {
    id: i64,
    grant: BuiltinGrant,
}

#[derive(Serialize, Clone, ToSchema)]
#[cfg_attr(test, derive(Debug, Deserialize, PartialEq))]
struct GrantWithSubject {
    r#type: SubjectType,
    id: i64,
    grant: BuiltinGrant,
}

#[derive(Deserialize, ToSchema)]
#[cfg_attr(test, derive(Debug, Serialize, PartialEq))]
struct SubjectAndResource {
    resource_type: String,
    resource_id: i64,
    subject_id: i64,
}

#[derive(Deserialize, ToSchema)]
#[cfg_attr(test, derive(Debug, Serialize, PartialEq))]
struct GrantWithSubjectAndResource {
    grant: BuiltinGrant,
    resource_type: String,
    resource_id: i64,
    subject_id: i64,
}

#[derive(Debug, thiserror::Error, EditoastError)]
#[editoast_error(base_id = "authz")]
enum AuthzError {
    #[error("Internal error")] #[editoast_error(status = 500, no_context)] Driver(
        #[from] AuthDriverError,
    ),
    #[error("Authorization error")] Authz(#[from] AuthorizationError),
}

#[utoipa::path(
    get,
    path = "",
    tag = "authz",
    responses((
        status = 200,
        description = "Get the info of the current user",
        body = inline(WhoamiResponse),
    ))
)]
async fn whoami(Extension(auth): AuthenticationExt) -> Result<Json<WhoamiResponse>> {
    let authorizer = auth.authorizer()?;
    let user_roles = authorizer
        .user_builtin_roles(authorizer.user_id()).await
        .map_err(AuthzError::from)?;

    Ok(
        Json(WhoamiResponse {
            id: authorizer.user_id(),
            name: authorizer.user_name(),
            roles: user_roles.into_iter().collect(),
        })
    )
}

#[utoipa::path(
    post, 
    path = "",
    tag = "authz",
    responses(
        (status = 200, description = "Get grants info of the current user for the given resources in body", body = inline(HashMap<BuiltinResourceType, Vec<ResourceIdGrant>>)),
    ),
)]
async fn current_grants(
    Extension(_auth): AuthenticationExt,
    Json(_body): Json<HashMap<BuiltinResourceType, Vec<i64>>>
) -> Result<Json<HashMap<BuiltinResourceType, Vec<ResourceIdGrant>>>> {
    // {
    //     "infra": [
    //       { "id": 1, "grant": "READER" },
    //       { "id": 2, "grant": "WRITER" },
    //       { "id": 3, "grant": "OWNER" }
    //     ],
    //     "timetable": [
    //       { "id": 12, "grant": "READER" }
    //     ]
    //   }
    Ok(Json(HashMap::new()))
}

#[utoipa::path(
    post, 
    path = "",
    tag = "authz",
    request_body(
        content = Vec<GrantWithSubjectAndResource>,
        description = "List of new authorization to add (ie grants a resouce to a person)"
    ),
    responses(
        (status = 201, description = "Grants updated"),
    ),
)]
async fn update_grants(
    Extension(_auth): AuthenticationExt,
    Json(_body): Json<Vec<GrantWithSubjectAndResource>>
) -> Result<impl IntoResponse> {
    // {
    //     "READER": ["can_read", "can_share_read"],
    //     "WRITER": ["can_read", "can_share_read" , "can_write" , "can_share_write"],
    //     "OWNER": ["can_read", "can_share_read" , "can_write" , "can_share_write" , "can_delete" , "can_share_ownership"]
    //   }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete, 
    path = "",
    tag = "authz",
    request_body(
        content = Vec<SubjectAndResource>,
        description = "List of authorizations to remove"
    ),
    responses(
        (status = 200, description = "Grants removed"),
    ),
)]
async fn remove_grants(
    Extension(_auth): AuthenticationExt,
    Json(_body): Json<Vec<SubjectAndResource>>
) -> Result<impl IntoResponse> {
    // {
    //     "READER": ["can_read", "can_share_read"],
    //     "WRITER": ["can_read", "can_share_read" , "can_write" , "can_share_write"],
    //     "OWNER": ["can_read", "can_share_read" , "can_write" , "can_share_write" , "can_delete" , "can_share_ownership"]
    //   }
    Ok(StatusCode::OK)
}

#[utoipa::path(
    get, 
    path = "",
    tag = "authz",
    params(ResourceTypeParam),
    responses(
        (status = 200, description = "Get privileges for each grant associated to the resource type", body = inline(HashMap<BuiltinGrant, Vec<BuiltinPrivilege>>)),
    ),
)]
async fn get_grant_privileges_for_resource_type(
    Extension(_auth): AuthenticationExt,
    Path(_resource_type): Path<String>
) -> Result<Json<HashMap<BuiltinGrant, Vec<BuiltinPrivilege>>>> {
    // {
    //     "READER": ["can_read", "can_share_read"],
    //     "WRITER": ["can_read", "can_share_read" , "can_write" , "can_share_write"],
    //     "OWNER": ["can_read", "can_share_read" , "can_write" , "can_share_write" , "can_delete" , "can_share_ownership"]
    //   }
    Ok(Json(HashMap::new()))
}

#[utoipa::path(
    post,
    path = "",
    tag = "authz",
    params(ResourceTypeParam, ResourceIdParam),
    request_body(
        content = Vec<i64>,
        description = "List of user's ID"
    ),
    responses(
        (status = 200, description = "Get grant of the specified resource for the given users", body = inline(Vec<GrantWithSubject>)),
    ),
)]
async fn subjects_grants_for_resource_id(
    Extension(_auth): AuthenticationExt,
    Path((_resource_type, _resource_id)): Path<(String, i64)>,
    Json(_users): Json<Vec<i64>>
) -> Result<Json<Vec<GrantWithSubject>>> {
    // [
    // { "type": "user", "id": 1, "grant": "WRITER" },
    // { "type": "group", "id": 2, "grant": "READER" },
    // { "type": "user", "id": 3, "grant": "OWNER" }
    // ]
    Ok(Json([].to_vec()))
}

// TODO: what about an admin ?
// We should do a pagination here
// Perhaps search by names ?
#[utoipa::path(
    get, 
    path = "",
    tag = "authz",
    responses(
        (status = 200, description = "Get list of users and groups that the connected user has access. Generally itself and the member of its groups.", body = inline(Vec<SubjectWithType>)),
    ),
)]
async fn list_subjects(Extension(_auth): AuthenticationExt) -> Result<Json<Vec<SubjectWithType>>> {
    // [
    //     { "type": "user", "id": 42, "name": "Leo" },
    //     { "type": "group", "id": 43, "name": "stdcm users" }
    //   ]
    Ok(Json([].to_vec()))
}

#[cfg(test)]
pub mod test {
    use axum::http::StatusCode;
    use rstest::rstest;
    use super::*;

    use editoast_authz::authorizer::StorageDriver;
    use editoast_authz::authorizer::UserInfo;
    use crate::models::auth::PgAuthDriver;
    use crate::models::fixtures::create_small_infra;
    use crate::views::test_app::TestAppBuilder;

    #[rstest]
    async fn me() {
        let app = TestAppBuilder::default_app();

        let request = app.get(&format!("/authz/me"));
        let response: WhoamiResponse = app.fetch(request).assert_status(StatusCode::OK).json_into();
        println!("{:?}", response);

        let expected = WhoamiResponse {
            id: -1,
            name: "Super User".to_string(),
            roles: vec![BuiltinRole::Admin],
        };

        assert!(expected == response);
    }

    #[rstest]
    async fn me_grants() {
        let app = TestAppBuilder::default_app();
        let db_pool = app.db_pool();
        let infra = create_small_infra(&mut db_pool.get_ok()).await;

        // Make a  request to check that the user has grants to the infra
        let request = app.get(&format!("/authz/me/grants"));
        let response: HashMap<BuiltinResourceType, Vec<i64>> = app
            .fetch(request)
            .assert_status(StatusCode::OK)
            .json_into();
        println!("{:?}", response);

        let mut expected: HashMap<BuiltinResourceType, Vec<i64>> = HashMap::new();
        expected.insert(BuiltinResourceType::infra, [infra.id].to_vec());

        assert!(expected == response);
    }

    #[rstest]
    async fn grants_resource_type() {
        let app = TestAppBuilder::default_app();

        let request = app.get(&format!("authz/grants/{resource_type}", resource_type = "infra"));
        let response: HashMap<BuiltinGrant, Vec<BuiltinPrivilege>> = app
            .fetch(request)
            .assert_status(StatusCode::OK)
            .json_into();
        println!("{:?}", response);

        let mut expected: HashMap<BuiltinGrant, Vec<BuiltinPrivilege>> = HashMap::new();
        expected.insert(
            BuiltinGrant::READER,
            [BuiltinPrivilege::can_read, BuiltinPrivilege::can_share_read].to_vec()
        );
        expected.insert(
            BuiltinGrant::WRITER,
            [
                BuiltinPrivilege::can_read,
                BuiltinPrivilege::can_share_read,
                BuiltinPrivilege::can_write,
                BuiltinPrivilege::can_share_write,
            ].to_vec()
        );
        expected.insert(
            BuiltinGrant::ADMIN,
            [
                BuiltinPrivilege::can_read,
                BuiltinPrivilege::can_share_read,
                BuiltinPrivilege::can_write,
                BuiltinPrivilege::can_share_write,
                BuiltinPrivilege::can_delete,
                BuiltinPrivilege::can_share_ownership,
            ].to_vec()
        );

        assert!(expected == response);
    }

    #[rstest]
    async fn check_grants_resource_id() {
        let app = TestAppBuilder::default_app();
        let db_pool = app.db_pool();
        let auth = PgAuthDriver::<BuiltinRole>::new(db_pool.clone());

        // Create an infra
        let infra = create_small_infra(&mut db_pool.get_ok()).await;

        // Create a user & asign it to the infra as a writer
        let user_id = auth
            .ensure_user(&UserInfo {identity: "user_1".to_string(), name:"User".to_string()}).await
            .expect("user should be created successfully");
        let body_grant_user_on_infra = vec![GrantWithSubjectAndResource {
            grant: BuiltinGrant::WRITER,
            resource_type: "infra".to_string(),
            resource_id: infra.id,
            subject_id: user_id
        }];
        let request_grant_user = app.post(&format!("authz/grants")).json(&body_grant_user_on_infra);
        app.fetch(request_grant_user).assert_status(StatusCode::NOT_MODIFIED);

        // Check the grants on the infra
        let request = app.get(
            &format!(
                "authz/grants/{resource_type}/{resource_id}",
                resource_type = "infra",
                resource_id = infra.id
            )
        );
        let response: Vec<GrantWithSubject> = app
            .fetch(request)
            .assert_status(StatusCode::OK)
            .json_into();
        let expected: Vec<GrantWithSubject> = vec![
            GrantWithSubject {
                r#type: SubjectType::User,
                id: user_id,
                grant: BuiltinGrant::WRITER,
            },
        ];
        assert!(expected == response);

        // Remove the user on the infra
        let body_remove_user_on_infra = vec![SubjectAndResource {
            resource_type: "infra".to_string(),
            resource_id: infra.id,
            subject_id: user_id
        }];
        let request_remove_user = app.delete(&format!("authz/grants")).json(&body_remove_user_on_infra);
        app.fetch(request_remove_user).assert_status(StatusCode::NOT_MODIFIED);


        // Check the grants on the infra
        let request2 = app.get(
            &format!(
                "authz/grants/{resource_type}/{resource_id}",
                resource_type = "infra",
                resource_id = infra.id
            )
        );
        let response2: Vec<GrantWithSubject> = app
            .fetch(request2)
            .assert_status(StatusCode::OK)
            .json_into();
        let expected2: Vec<GrantWithSubject> = vec![];
        assert!(expected2 == response2);
    }

    #[rstest]
    async fn list_subjects() {
        let app = TestAppBuilder::default_app();

        let request = app.get(&format!("/subjects"));
        let response: Vec<SubjectWithType> = app
            .fetch(request)
            .assert_status(StatusCode::OK)
            .json_into();
        println!("{:?}", response);

        let expected: Vec<SubjectWithType> = [
            SubjectWithType {
                id: -1,
                name: "Super User".to_string(),
                r#type: SubjectType::User,
            },
        ].to_vec();

        assert!(expected == response);
    }
}
