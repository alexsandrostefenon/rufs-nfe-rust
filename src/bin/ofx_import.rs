use std::str::FromStr;

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use regex::Regex;
use reqwest::StatusCode;
use rufs_nfe_rust::{crud::{account_repository::AccountRepository, ofx_import_repository::{InsertOfxImportParams, OfxImportRepository}}, models::{ofx_import::OfxImport, request_payment::RequestPayment}};
use rust_decimal::{Decimal, prelude::FromPrimitive};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, postgres::PgConnectOptions};
use time::OffsetDateTime;
use tokio::{fs::File, io::AsyncReadExt};
use ofx_rs::types::{OfxDateTime};

fn ofx_to_naive_local(ofx_dt: &OfxDateTime) -> Option<NaiveDateTime> {
    // Access the underlying time::OffsetDateTime (via Deref or .as_ref())
    let odt: &OffsetDateTime = ofx_dt.as_offset_date_time();

    let date = NaiveDate::from_ymd_opt(
        odt.year(),
        odt.month() as u8 as u32,
        odt.day() as u32,
    )?;

    let time = NaiveTime::from_hms_nano_opt(
        odt.hour() as u32,
        odt.minute() as u32,
        odt.second() as u32,
        0,
    )?;

    Some(NaiveDateTime::new(date, time))
}

async fn import(message :&Value) -> Result<(), Box<dyn std::error::Error>> {
	let Some(auth_token) = message.get("authorization") else {
		return Err(format!("Missing field authorization in message"))?;
	};

	let Some(auth_token) = auth_token.as_str() else {
		return Err(format!("Field ath is not string."))?;
	};

	#[cfg(debug_assertions)]
	let url_base = format!("http://localhost:8081/rest/");
	#[cfg(not(debug_assertions))]
	let url_base = format!("http://rufs-nfe:8080/rest/");
	let client = reqwest::Client::new();

	let post = async |schema_name_snake: &str, obj: &Value| -> Result<Value, Box<dyn std::error::Error>> {
		let url = format!("{url_base}{schema_name_snake}");
		#[cfg(debug_assertions)]
		println!("[post({schema_name_snake})] {url}");
		let res = client.post(url).bearer_auth(auth_token).json(obj).send().await?;
		let status = res.status();

		if status == StatusCode::OK {
			match res.json().await {
				Ok(value) => return Ok(value),
				Err(err) => {
					return Err(format!("{err}"))?;
				},
			}
		} else {
			#[cfg(debug_assertions)]
			eprintln!("[import_document.post({schema_name_snake})] obj : {obj}");
			let text = res.text().await?;
			return Err(text)?;
		}
	};

	let publish = async |schema_name_snake :&str, primary_keys :&[&str], obj :&Value, replace: bool| -> Result<Value, Box<dyn std::error::Error>> {
		#[cfg(debug_assertions)]
		println!("[publish({schema_name_snake}, {:?})] : {:?}", primary_keys, obj);
		let mut query_list = vec![];

		for primary_key_name in primary_keys {
			#[cfg(debug_assertions)]
			println!("[import_document.primary_key_name {primary_key_name}] starting ...");
			let Some(primary_key) = obj.get(primary_key_name) else {
				let str = serde_json::to_string_pretty(obj)?;
				eprintln!("[import_document.merge.primary_key_name] error : {str}.");
				return Err(format!("Missing field '{primary_key_name}' in structure {schema_name_snake} in parsed object : {str}"))?;
			};

			let primary_key = match primary_key {
				Value::Number(number) => number.to_string(),
				Value::String(value) => value.to_string(),
				_ => return Err(format!("Invalid primary_key : {primary_key}"))?,
			};

			query_list.push(format!("{primary_key_name}={primary_key}"));
			//#[cfg(debug_assertions)]
			//println!("[import_document.primary_key_name {primary_key_name}] ... exited");
		}

		let url = format!("{url_base}{schema_name_snake}?{}", query_list.join("&"));

		let method;
		#[cfg(debug_assertions)]
		println!("[import_document put/patch] {url}, starting ...");

		let res = if replace {
			method = "put";
			client.put(&url).bearer_auth(auth_token).json(&obj).send().await?
		} else {
			method = "patch";
			client.patch(&url).bearer_auth(auth_token).json(&obj).send().await?
		};

		#[cfg(debug_assertions)]
		println!("[import_document put/patch] ... exited");

		let status = res.status();

		let obj = if status != StatusCode::OK {
			let text = res.text().await?;

			if text.starts_with("Missing data in") {
				post(schema_name_snake, &obj).await?
			} else {
				eprintln!("[import_document.merge.publish()]\ncurl -X {method} {url} -d '{obj}' -H 'Content-Type: application/json' -H 'authorization: Bearer {auth_token}';\nerror message : {text}");
				return Err(text)?;
			}
		} else {
			let value = res.json::<Value>().await?;

			if let Some(list) = value.as_array() {
				if list.len() == 0 {
					post(schema_name_snake, &obj).await?
				} else {
					return Err(format!("Bad put/patch response : {:?}", list))?;
				}
			} else {
				value
			}
		};

		#[cfg(debug_assertions)]
		println!("[import_document.publish({schema_name_snake})] ... finished");
		return Ok(obj);
	};

	let Some(file_path) = message.get("file") else {
		Err(r#"Missing field "file" in broker message !"#)?
	};

	let Some(file_path) = file_path.as_str() else {
		Err(r#"Field "file" in broker message is not string !"#)?
	};

    let contents = {
        let mut file = match File::open(file_path).await {
			Ok(file) => file,
			Err(err) => {
				eprintln!("[ofx_import.process_broker_message] File::open({file_path}) : {err}");
				return Err(err)?;
			}
		};

        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).await?;
        bytes
    };

	let regex = Regex::new(r#"(?P<customer>\d{8,14})-(?P<user>\w+)"#)?;

	let Some(cap) = regex.captures(file_path) else {
		return Err(format!("Missing customer/user from file_path ({file_path})."))?;
	};

	let Some(customer) = cap.name("customer") else {
		return Err(format!("Missing customer from file_path ({file_path})."))?;
	};

	let Some(user) = cap.name("user") else {
		return Err(format!("Missing user from file_path ({file_path})."))?;
	};

	let text = std::str::from_utf8(&contents)?;
	let doc = ofx_rs::parse(text)?;
	let a = doc.banking().unwrap();
	let b = a.statement_responses();
	let database_url = rufs_base_rust::rufs_micro_service::RufsMicroService::build_db_uri(None, None, None, None, Some("rufs_nfe"), None);
	let sql = format!("SET search_path TO public, rufs_customer_{}", customer.as_str());
	let options = PgConnectOptions::from_str(&database_url)?;//.log_statements(tracing::log::LevelFilter::Debug);
	let pool = sqlx::postgres::PgPoolOptions::new()
	.after_connect(move |conn, _meta| Box::pin({
		let value = sql.clone();
		async move {
			sqlx::query(AssertSqlSafe(value.as_str()))
				.execute(conn).await?;
			Ok(())
		}
	}))
	.connect_with(options).await?;

	let ofx_import_repository = OfxImportRepository::new(pool.clone());

	for c in b {
		if let Some(d) = c.response() {
			let mut balance = if let Some(balance) = d.ledger_balance() {
				balance.amount().as_decimal().as_f64()
			} else {
				0.0
			};

			let bank_account = d.bank_account();

			if let Some(e) = d.transaction_list() {
				let bank_id = bank_account.bank_id().to_string();
				let account_id = bank_account.account_id().to_string();
				let id = format!("{bank_id}-{account_id}-{}_a_{}", e.start(), e.end());
				println!("id : {id}");

				for item in e.transactions().iter().rev() {
					let fit_id = item.fit_id().to_string();
					let transaction_type = item.transaction_type().to_string();
					let date_posted = ofx_to_naive_local(item.date_posted()).unwrap_or_default();
					let amount = item.amount().as_decimal();

					let memo = if let Some(memo) = item.memo() {
						Some(memo.to_string())
					} else {
						eprintln!("Missing memo from item '{:?}'.", item);
						None
					};

					if ofx_import_repository.get(bank_id.clone(), account_id.clone(), fit_id.clone()).await?.is_none() {
						let _res = ofx_import_repository.insert(&InsertOfxImportParams{ bank_id: bank_id.clone(), account_id: account_id.clone(), fit_id, transaction_type, date_posted, amount, balance: Decimal::from_f64(balance).unwrap_or_default(), memo, request_payment: None }).await?;
					}

					balance -= amount.as_f64();
				}
			}
		}
	}

	println!("Processing unmatched registers...");

	let list = ofx_import_repository.get_all().await?;
	let account_repository = AccountRepository::new(pool.clone());
	let accounts = account_repository.get_all().await?;
	//let request_payment_repository = RequestPaymentRepository::new(pool.clone());
	let regex_date_ref = Regex::new(r#"\s?(?P<day>[0123]\d)\s?(?P<month>[01]\d)$"#)?;
	let regex_memo = Regex::new(r#"^(?P<type>ON|DA|RSHOP|PIX TRANSF|PIX QRS|DEV PIX|RSCSS|RSCCS|PAY|SAQUE|REND) (?P<name>.*)"#)?;
	let regex_itau = Regex::new(r#"^(?P<agency>\d{4})(?P<account>\d{5})(?P<account_dv>\d)$"#)?;

	for item in list {
		let (regex_account, bank_code) = if item.bank_id == "0341" {
			(&regex_itau, "341")
		} else {
			continue;
		};
	
		let Some(cap) = regex_account.captures(&item.account_id) else {
			eprintln!("Broken account_id from '{}', item : {:?}.", item.account_id, item);
			continue;
		};

		let Some(agency) = cap.name("agency") else {
			eprintln!("Missing agency from account_id '{}', item : {:?}.", item.account_id, item);
			continue;
		};

		let Some(account) = cap.name("account") else {
			eprintln!("Missing account from account_id '{}', item : {:?}.", item.account_id, item);
			continue;
		};

		let Some(account_dv) = cap.name("account_dv") else {
			eprintln!("Missing account_dv from account_id '{}', item : {:?}.", item.account_id, item);
			continue;
		};

		let account_with_dv = format!("{}-{}", account.as_str(), account_dv.as_str());

		let Some(account) = accounts.iter().find(|&account| {
			if let Some(x) = &account.bank_code && x == bank_code {
				if let Some(x) = &account.agency && x == agency.as_str() {
					if let Some(x) = &account.number && x == account_with_dv.as_str() {
						return true;
					}
				}
			}

			false
		}) else {
			eprintln!("Missing account from {bank_code}, agency {}, account_with_dv {account_with_dv}.", agency.as_str());
			continue;
		};

		let date = if let Some(date) = item.date_ref {
			date
		} else {
			let Some(ref memo) = item.memo else {
				eprintln!("Missing memo from item '{:?}'.", item);
				continue;
			};

			let (day, month, pos_end) = if let Some(cap) = regex_date_ref.captures(memo.as_str()) {
				(cap.name("day"), cap.name("month"), cap.get(0).unwrap().start())
			} else {
				(None, None, memo.len())
			};

			let Some(cap) = regex_memo.captures(&memo[0..pos_end]) else {
				eprintln!("Broken memo from '{memo}', item : {:?}.", item);
				continue;
			};

			let Some(transfer_media) = cap.name("type") else {
				eprintln!("Missing type from memo '{memo}', item : {:?}.", item);
				continue;
			};

			let Some(origin_dest) = cap.name("name") else {
				eprintln!("Missing name from memo '{memo}', item : {:?}.", item);
				continue;
			};

			let date = if let Some(day) = day && let Some(month) = month {
				let str = format!("2026-{}-{} 00:00:00", month.as_str(), day.as_str());
				let res = NaiveDateTime::parse_from_str(&str, "%Y-%m-%d %H:%M:%S")?;
				res
			} else {
				if day.is_some() || month.is_some() {
					eprintln!("broken day ({:?}) / month ({:?}), item : {:?}", day, month, item);
				}

				item.date_posted
			};
/*
			let _res = sqlx::query_as::<_, OfxImport>(r#"UPDATE ofx_import SET date_ref=$1,transfer_media=$2,origin_dest=$3 WHERE bank_id=$4 and account_id=$5 and fit_id=$6 RETURNING *"#)
			.bind(date)
			.bind(transfer_media.as_str())
			.bind(origin_dest.as_str())
			.bind(&item.bank_id)
			.bind(&item.account_id)
			.bind(&item.fit_id)
			.fetch_one(&pool).await?;
		*/
			let obj = json!({"dateRef": date, "transferMedia": transfer_media.as_str(), "originDest": origin_dest.as_str(), "bankId": &item.bank_id, "accountId": &item.account_id, "fitId": &item.fit_id});
			let _res = publish("ofx_import", &["bankId", "accountId", "fitId"], &obj, true).await?;
			date
		};

		#[cfg(debug_assertions)]
		println!("SELECT * FROM rufs_customer_{}.request_payment WHERE account={} and CAST(due_date AS date)='{}' and payday IS NULL and abs(abs(value) - abs({})) <= 0.01;", customer.as_str(), account.id, date, item.amount);

        let list_payments = sqlx::query_as::<_, RequestPayment>(r#"SELECT * FROM request_payment WHERE account=$1 and CAST(due_date AS date)=$2 and payday IS NULL and abs(abs(value) - abs($3)) <= 0.01"#)
        .bind(account.id)
        .bind(date)
        .bind(item.amount)
        .fetch_all(&pool)
        .await?;

		if let Some(request_payment) = list_payments.iter().find(|&x| (x.value.abs() - item.amount.abs()).abs() <= Decimal::new(1, 2)) {
			/*
			#[cfg(debug_assertions)]
			println!("UPDATE rufs_customer_{}.request_payment SET payday = '{}',number = coalesce(number,'{}') WHERE id = {}", customer.as_str(), item.date_posted, item.fit_id, request_payment.id);
			// TODO : fazer o PATCH via REST, usando o "auth_token" que foi informado, assim evita seja feita alteração por usuário sem autorização.
			let _res = sqlx::query_as::<_, RequestPayment>(r#"UPDATE request_payment SET payday = $1,number = coalesce(number,$2) WHERE id = $3 RETURNING *"#)
			.bind(&item.date_posted)
			.bind(&item.fit_id)
			.bind(request_payment.id)
			.fetch_one(&pool).await?;
		*/
			let obj = json!({"payday": item.date_posted, "number": &item.fit_id, "id": request_payment.id});
			let _res = publish("request_payment", &["id"], &obj, true).await?;
		/*
			#[cfg(debug_assertions)]
			println!("UPDATE rufs_customer_{}.ofx_import SET request_payment = {},date_last_change = CURRENT_TIMESTAMP WHERE bank_id = '{}' and account_id = '{}' and fit_id = {};", customer.as_str(), request_payment.id, item.bank_id, item.account_id, item.fit_id);
			let _res = sqlx::query_as::<_, OfxImport>(r#"UPDATE ofx_import SET request_payment=$1,date_last_change=CURRENT_TIMESTAMP WHERE bank_id = $2 and account_id = $3 and fit_id = $4 RETURNING *"#)
			.bind(request_payment.id)
			.bind(&item.bank_id)
			.bind(&item.account_id)
			.bind(&item.fit_id)
			.fetch_one(&pool).await?;
		*/
			let obj = json!({"requestPayment": request_payment.id, "bankId": &item.bank_id, "accountId": &item.account_id, "fitId": &item.fit_id});
			let _res = publish("ofx_import", &["bankId", "accountId", "fitId"], &obj, true).await?;
		} else {
			if item.amount <= Decimal::new(0, 2) || item.amount >= Decimal::new(200, 2) {
				println!("Missing request_payment for ofx : {:?}", item);
			}
		}
	}

    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(feature = "kafka")]
    {
		let query = std::env::var("CONNECT_BOOTSTRAP_SERVERS").unwrap_or("127.0.0.1:9092".to_owned());
		let re = regex::Regex::new(r"(?P<host>[\w\.\-]{1,64}):(?P<port>\d{1,5})").unwrap();
		let cap = re.captures(&query).unwrap();
		let host = cap.name("host").unwrap().as_str().to_string();
		let port: u16 = cap.name("port").unwrap().as_str().parse().unwrap();
		let bootstrap_addrs = vec![samsa::prelude::BrokerAddress {host, port}];

		let partitions = vec![0];
		let topic_name = "ofx".to_string();
		let assignment = samsa::prelude::TopicPartitionsBuilder::new().assign(topic_name, partitions).build();

		let consumer = samsa::prelude::ConsumerBuilder::<samsa::prelude::TcpConnection>::new(bootstrap_addrs,assignment).await.unwrap().build();

		use futures::{StreamExt};
		let stream = consumer.into_stream();
		// have to pin streams before iterating
		tokio::pin!(stream);

		// Stream will do nothing unless consumed.
		//while let Some(Ok(part)) = parts.next().await {
		while let Some(Ok(batch)) = stream.next().await {
			for it in batch {
				let bytes = it.value;
				let message = std::str::from_utf8(&bytes);

				match message {
					Ok(message) => {
						let value = serde_json::from_str::<Value>(message);

						match value {
								Ok(value) => {
									if let Err(err) = import(&value).await {
										eprintln!("[ofx_import.main] Error of process_broker_message({message}) : {}", err);
									}
								},
								Err(err) => eprintln!("[ofx_import.main] Kafaka value is not valid json ({message}) : {}", err),
							}
					},
					Err(err) => eprintln!("[ofx_import.main] Kafaka value is not utf8 string : {}", err),
				}
			}
		}
    }
    #[cfg(not(feature = "kafka"))]
	{
        let host = std::env::var("REDIS_HOST").unwrap_or("127.0.0.1".to_owned());
        let client = redis::Client::open(format!("redis://{host}/")).map_err(|err| format!("Redis failt : {err}"))?;
		let mut con = client.get_connection().expect("conn");

		const GROUP_NAME: &str = "nfe_group";
		let res: Result<(), _> = redis::Commands::xgroup_create_mkstream(&mut con, "ofx", GROUP_NAME, "$");

		if let Err(e) = res {
			println!("[ofx_import.main] Group already exists: {e:?}")
		}

		let opts = redis::streams::StreamReadOptions::default().block(10000).group(GROUP_NAME, "ofx-import-1");

		loop {
			let srr: Result<redis::streams::StreamReadReply, redis::RedisError> = redis::Commands::xread_options(&mut con,
				&["ofx"],
				&[">"],
				&opts);

			let srr = match srr {
				Ok(srr) => srr,
				Err(err) => {
					eprintln!("[ofx_import.main] {err}");
					break;
				},
			};

			for redis::streams::StreamKey { key, ids } in srr.keys {
				println!("[ofx_import.main] V1.1.1.2606251 Stream key {key}");
				let mut list_id = vec![];

				for redis::streams::StreamId { id, map } in ids {
					println!("[ofx_import.main] Redis Events Stream : ID {id}");

					for (n, s) in map {
						println!("[ofx_import.main] Redis Events Stream : Stream n {n}");

						if let redis::Value::BulkString(bytes) = s {
							let message = std::str::from_utf8(&bytes);

							match message {
								Ok(message) => {
									println!("[ofx_import.main] Redis Events Stream : {message}.");
									let value = serde_json::from_str::<Value>(message);

									match value {
											Ok(value) => {
												if let Err(err) = import(&value).await {
													eprintln!("[ofx_import.main] Redis Events Stream : Error of process_broker_message({message}) : {}", err);
												}
											},
											Err(err) => eprintln!("[ofx_import.main] Redis Events Stream : value is not valid json ({message}) : {}", err),
										}
								},
								Err(err) => eprintln!("[ofx_import.main] Redis Events Stream : value is not utf8 string : {}", err),
							}
						} else {
							panic!("Weird data")
						}
					}

					list_id.push(id);
				}

				redis::TypedCommands::xack(&mut con, key, GROUP_NAME, &list_id).expect("ack");
			}
		}
	}

	Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
	use tracing_subscriber::EnvFilter;

    #[tokio::test]
    async fn main() -> Result<(), Box<dyn std::error::Error>> {
		tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new("info,sqlx::query=debug"))
        .init();
	
		let list = [
  			"0BBB-AAAACCCCCV-20260810100000_a_20261105100000.ofx",
		];

		let customer_user = "12345678901.guest";
		let password = "e10adc3949ba59abbe56e057f20f883e";
		let client = reqwest::Client::new();
		let res = client.post("http://localhost:8080/nfe/rest/login").json(&json!({"user": customer_user, "password": password})).send().await?;
		let status = res.status();

		let login_response = if status == reqwest::StatusCode::OK {
			let res: Value = res.json().await?;
			res
		} else {
			let text = res.text().await?;
			return Err(text)?;
		};

		let mut message = json!({});
		message["authorization"] = login_response.get("jwtHeader").ok_or("Missing jwtHeader in login response!")?.clone();

		for item in list {
			message["file"] = json!(format!("data/12345678901-guest-{item}"));
			crate::import(&message).await?;
		}

        Ok(())
    }
}
