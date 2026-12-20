use mysql::prelude::Queryable;
use mysql::{params, PooledConn};

use crate::common::{BankAccount, Credential, License, User};
use crate::error::{Error, ErrorKind, Result};

mod bank_account;
mod license;

pub use bank_account::*;
pub use license::*;

pub fn user_list(conn: &mut PooledConn, active: Option<bool>) -> Result<Vec<User>> {
    let stmt = conn.prep(
        "SELECT user_id, user_key, firstname, lastname, nickname
        FROM users
        WHERE :active IS NULL OR :active = active;",
    )?;

    let params = params! {
        "active" => &active,
    };

    let map = |(user_id, user_key, firstname, lastname, nickname)| {
        User::from_info(user_id, user_key, firstname, lastname, nickname)
    };

    let users = conn.exec_map(&stmt, &params, &map)?;
    Ok(users)
}

pub fn user_info(conn: &mut PooledConn, user_id: u64) -> Result<User> {
    let stmt = conn.prep(
        "SELECT
            user_id,
            user_key,
            firstname,
            lastname,
            nickname
        FROM users
        WHERE user_id = :user_id;",
    )?;

    let params = params! {
        "user_id" => &user_id,
    };

    let mut row: mysql::Row = match conn.exec_first(&stmt, &params)? {
        None => return Err(Error::new(ErrorKind::Missing, "User not found")),
        Some(row) => row,
    };

    let user = User::from_info(
        row.take("user_id").unwrap(),
        row.take("user_key").unwrap(),
        row.take("firstname").unwrap(),
        row.take("lastname").unwrap(),
        row.take("nickname").unwrap(),
    );

    Ok(user)
}

pub fn user_detailed(conn: &mut PooledConn, user_id: u64) -> Result<User> {
    let stmt = conn.prep(
        "SELECT
            users.user_id,
            user_key,
            users.enabled AS user_enabled,
            users.active AS user_active,
            cr.credential_id AS credential_id,
            cr.enabled AS credential_enabled,
            cr.salt AS credential_salt,
            cr.since AS credential_since,
            firstname,
            lastname,
            nickname,
            address,
            email,
            phone,
            birth_date,
            birth_location,
            nationality,
            gender,
            height,
            weight,
            image_url,
            ba.id AS ba_id,
            ba.iban AS ba_iban,
            ba.bic AS ba_bic,
            ba.institute AS ba_institute,
            lm.id AS license_main_id,
            lm.number AS license_main_number,
            lm.name AS license_main_name,
            lm.issued AS license_main_issued,
            lm.expiration AS license_main_expiration,
            lm.file_url AS license_main_file_url,
            le.id AS license_extra_id,
            le.number AS license_extra_number,
            le.name AS license_extra_name,
            le.issued AS license_extra_issued,
            le.expiration AS license_extra_expiration,
            le.file_url AS license_extra_file_url,
            note
        FROM users
        LEFT JOIN user_credentials cr ON users.credential = cr.credential_id
        LEFT JOIN bank_accounts ba ON users.bank_account = ba.id
        LEFT JOIN licenses lm ON users.license_main = lm.id
        LEFT JOIN licenses le ON users.license_extra = le.id
        WHERE users.user_id = :user_id;",
    )?;

    let params = params! {
        "user_id" => &user_id,
    };

    let mut row: mysql::Row = match conn.exec_first(&stmt, &params)? {
        None => return Err(Error::new(ErrorKind::Missing, "User not found")),
        Some(row) => row,
    };

    let user = User {
        id: row.take("user_id").unwrap(),
        key: row.take("user_key").unwrap(),
        enabled: row.take("user_enabled").unwrap(),
        active: row.take("user_active").unwrap(),
        credential: row
            .take::<Option<u32>, &str>("credential_id")
            .unwrap()
            .map(|id| Credential {
                id: Some(id),
                enabled: row.take("credential_enabled").unwrap(),
                login: None,
                password: None,
                salt: row.take("credential_salt").map(|s: Vec<u8>| hex::encode(s)),
                since: row.take("credential_since").unwrap(),
            }),
        firstname: row.take("firstname").unwrap(),
        lastname: row.take("lastname").unwrap(),
        nickname: row.take("nickname").unwrap(),
        address: row.take("address").unwrap(),
        email: row.take("email").unwrap(),
        phone: row.take("phone").unwrap(),
        birth_date: row.take("birth_date").unwrap(),
        birth_location: row.take("birth_location").unwrap(),
        nationality: row.take("nationality").unwrap(),
        gender: row.take("gender").unwrap(),
        height: row.take("height").unwrap(),
        weight: row.take("weight").unwrap(),
        image_url: row.take("image_url").unwrap(),
        bank_account: row.take::<Option<u32>, &str>("ba_id").unwrap().map(|id| BankAccount {
            id,
            iban: row.take("ba_iban").unwrap(),
            bic: row.take("ba_bic").unwrap(),
            institute: row.take("ba_institute").unwrap(),
        }),
        license_main: row
            .take::<Option<u32>, &str>("license_main_id")
            .unwrap()
            .map(|id| License {
                id,
                number: row.take("license_main_number").unwrap(),
                name: row.take("license_main_name").unwrap(),
                issued: row.take("license_main_issued").unwrap(),
                expiration: row.take("license_main_expiration").unwrap(),
                file_url: row.take("license_main_file_url").unwrap(),
            }),
        license_extra: row
            .take::<Option<u32>, &str>("license_extra_id")
            .unwrap()
            .map(|id| License {
                id,
                number: row.take("license_extra_number").unwrap(),
                name: row.take("license_extra_name").unwrap(),
                issued: row.take("license_extra_issued").unwrap(),
                expiration: row.take("license_extra_expiration").unwrap(),
                file_url: row.take("license_extra_file_url").unwrap(),
            }),
        note: row.take("note").unwrap(),
    };

    Ok(user)
}

pub fn user_image(conn: &mut PooledConn, user_id: u64) -> Result<Option<String>> {
    let stmt = conn.prep(
        "SELECT
            image_url
        FROM users
        WHERE user_id = :user_id;",
    )?;

    let params = params! {
        "user_id" => &user_id,
    };

    let image_url: Option<Option<String>> = conn.exec_first::<Option<String>, _, _>(&stmt, &params)?;
    Ok(image_url.unwrap())
}

pub fn user_create(conn: &mut PooledConn, user: &mut User) -> Result<u64> {
    user.key = match crate::common::check_user_key(&user.key) {
        Err(_) => Some(crate::common::random_string(6)),
        Ok(key) => Some(key),
    };

    user.email = crate::common::check_user_email(&user.email).ok();

    let stmt = conn.prep(
        "INSERT INTO users (user_key, enabled, active, firstname, lastname, nickname,
        address, email, phone, birth_date, birth_location, nationality, gender, height, weight, image_url,
        note)
    VALUES (:user_key, :enabled, :active, :firstname, :lastname, :nickname,
        :address, :email, :phone, :birth_date, :birth_location, :nationality, :gender, :height, :weight, :image_url,
        :note);",
    )?;

    let params = params! {
        "user_key" => &user.key,
        "enabled" => user.enabled.unwrap_or(true),
        "active" => user.active.unwrap_or(true),
        "firstname" => &user.firstname,
        "lastname" => &user.lastname,
        "nickname" => &user.nickname,
        "address" => &user.address,
        "email" => &user.email,
        "phone" => &user.phone,
        "birth_date" => &user.birth_date,
        "birth_location" => &user.birth_location,
        "nationality" => &user.nationality,
        "gender" => &user.gender,
        "height" => &user.height,
        "weight" => &user.weight,
        "image_url" => &user.image_url,
        "note" => &user.note,
    };

    conn.exec_drop(&stmt, &params)?;

    Ok(conn.last_insert_id())
}

pub fn user_edit(conn: &mut PooledConn, user_id: u64, user: &mut User) -> Result<()> {
    crate::common::check_user_key(&user.key)?;
    user.email = crate::common::check_user_email(&user.email).ok();

    let stmt = conn.prep(
        "UPDATE users SET
        user_key = ?,
        enabled = ?,
        active = ?,
        firstname = ?,
        lastname = ?,
        nickname = ?,
        address = ?,
        email = ?,
        phone = ?,
        birth_date = ?,
        birth_location = ?,
        nationality = ?,
        gender = ?,
        height = ?,
        weight = ?,
        image_url = ?,
        note = ?
        WHERE user_id = ?;",
    )?;

    let params: Vec<mysql::Value> = vec![
        user.key.clone().into(),
        user.enabled.into(),
        user.active.into(),
        user.firstname.clone().into(),
        user.lastname.clone().into(),
        user.nickname.clone().into(),
        user.address.clone().into(),
        user.email.clone().into(),
        user.phone.clone().into(),
        user.birth_date.into(),
        user.birth_location.clone().into(),
        user.nationality.clone().into(),
        user.gender.clone().into(),
        user.height.into(),
        user.weight.into(),
        user.image_url.clone().filter(|s| !s.trim().is_empty()).into(),
        user.note.clone().into(),
        user_id.into(),
    ];

    conn.exec_drop(&stmt, &params)?;
    Ok(())
}

pub fn user_delete(conn: &mut PooledConn, user_id: u64) -> Result<()> {
    let stmt = conn.prep("DELETE u FROM users u WHERE u.user_id = :user_id;")?;
    let params = params! {
        "user_id" => user_id,
    };

    conn.exec_drop(&stmt, &params)?;
    Ok(())
}

pub fn user_created_true(conn: &mut PooledConn, user_key: &str) -> Result<Option<u64>> {
    let stmt = conn.prep("SELECT user_id FROM users WHERE user_key = :user_key;")?;
    let params = params! { "user_key" => user_key };
    let user_id: Option<u64> = conn.exec_first(&stmt, &params)?;

    Ok(user_id)
}

pub fn user_password_info(conn: &mut PooledConn, user_id: u64) -> Result<Option<Credential>> {
    let stmt = conn.prep(
        "SELECT uc.credential_id, uc.enabled AS credential_enabled, uc.salt, uc.since
        FROM user_credentials uc 
        JOIN users u ON u.credential = uc.credential_id
        WHERE u.user_id = :user_id;",
    )?;

    let params = params! {
        "user_id" => &user_id,
    };

    let mut row: mysql::Row = match conn.exec_first(&stmt, &params)? {
        None => return Ok(None),
        Some(row) => row,
    };

    let creditial = Credential {
        id: row.take("credential_id").unwrap(),
        enabled: row.take("credential_enabled").unwrap(),
        login: None,
        password: None,
        salt: row.take("salt").map(|s: Vec<u8>| hex::encode(s)),
        since: row.take("since").unwrap(),
    };

    Ok(Some(creditial))
}

pub fn user_password_create(conn: &mut PooledConn, user_id: u64, hash_string: &str, salt_string: &str) -> Result<()> {
    if user_password_info(conn, user_id)?.is_some() {
        return Err(Error::new(ErrorKind::Duplicate, "User credential already exists"));
    }

    let salt: Vec<u8> = crate::common::decode_hash128(salt_string)?;
    let salted_hash: Vec<u8> = crate::common::decode_hash256(hash_string)?;

    let pepper: Vec<u8> = crate::common::random_bytes(16);
    let peppered_hash: Vec<u8> = crate::common::hash_sha256(&salted_hash, &pepper);

    let stmt_uc = conn.prep(
        "INSERT INTO user_credentials (salt, pepper, sp_hash, since)
        VALUES(:salt, :pepper, :sp_hash, UTC_TIMESTAMP());",
    )?;

    let params_uc = params! {
        "salt" => &salt,
        "pepper" => &pepper,
        "sp_hash" => &peppered_hash,
    };

    conn.exec_drop(&stmt_uc, &params_uc)?;
    let credential_id = conn.last_insert_id();

    let stmt_user = conn.prep(
        "UPDATE users
        SET credential = :credential_id
        WHERE user_id = :user_id;",
    )?;

    let params_user = params! {
        "user_id" => &user_id,
        "credential_id" => &credential_id,
    };

    conn.exec_drop(&stmt_user, &params_user)?;

    Ok(())
}

pub fn user_password_edit(conn: &mut PooledConn, user_id: u64, hash_string: &str, salt_string: &str) -> Result<()> {
    let user_credential = match user_password_info(conn, user_id)? {
        None => return Err(Error::new(ErrorKind::Missing, "User credential not found")),
        Some(credential) => credential,
    };

    let salt: Vec<u8> = crate::common::decode_hash128(salt_string)?;
    let salted_hash: Vec<u8> = crate::common::decode_hash256(hash_string)?;

    let pepper: Vec<u8> = crate::common::random_bytes(16);
    let peppered_hash: Vec<u8> = crate::common::hash_sha256(&salted_hash, &pepper);

    let stmt = conn.prep(
        "UPDATE user_credentials
        SET salt = :salt, pepper = :pepper, sp_hash = :sp_hash, since = UTC_TIMESTAMP()
        WHERE credential_id = :credential_id;",
    )?;
    let params = params! {
        "credential_id" => &user_credential.id,
        "salt" => &salt,
        "pepper" => &pepper,
        "sp_hash" => &peppered_hash,
    };

    conn.exec_drop(&stmt, &params)?;
    Ok(())
}

pub fn user_password_delete(conn: &mut PooledConn, user_id: u64) -> Result<()> {
    let user_credential = match user_password_info(conn, user_id)? {
        None => return Err(Error::new(ErrorKind::Missing, "User credential not found")),
        Some(credential) => credential,
    };

    let stmt = conn.prep(
        "DELETE uc
        FROM user_credentials uc
        WHERE uc.credential_id = :credential_id;",
    )?;

    let params = params! {
        "credential_id" => &user_credential.id,
    };

    conn.exec_drop(&stmt, &params)?;

    // The users.credential is automatically deleted from the users table due to cascading on delete is null

    Ok(())
}

pub fn user_key_salt_value(conn: &mut PooledConn, user_key: &str) -> Result<Vec<u8>> {
    let stmt = conn.prep(
        "SELECT uc.salt
        FROM users u
        JOIN user_credentials uc ON uc.credential_id = u.credential
        WHERE user_key = :user_key;",
    )?;
    let params = params! {
        "user_key" => &user_key
    };

    match conn.exec_first::<Vec<u8>, _, _>(&stmt, &params)? {
        None => Err(Error::new(ErrorKind::Missing, "User not found")),
        Some(salt) => Ok(salt),
    }
}
