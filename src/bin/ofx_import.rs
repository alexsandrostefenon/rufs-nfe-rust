use regex::Regex;
use serde_json::{Value};
use tokio::{fs::File, io::AsyncReadExt};

async fn import(message :&Value) -> Result<(), Box<dyn std::error::Error>> {
	let Some(file_path) = message.get("file") else {
		Err(r#"Missing field "file" in broker message !"#)?
	};

	let Some(file_path) = file_path.as_str() else {
		Err(r#"Field "file" in broker message is not string !"#)?
	};

	let Some(auth_token) = message.get("authorization") else {
		return Err(format!("Missing field authorization in message"))?;
	};

	let Some(auth_token) = auth_token.as_str() else {
		return Err(format!("Field ath is not string."))?;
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
/*
	let repository = {
		let database_url = rufs_base_rust::rufs_micro_service::RufsMicroService::build_db_uri(None, None, None, None, Some("rufs_nfe"), None);
		let pool = sqlx::postgres::PgPoolOptions::new()
		.after_connect(|conn, _meta| Box::pin(async move {
			sqlx::query("SET search_path TO auth, public")
				.execute(conn).await?;
			Ok(())
		}))
		.connect(&database_url).await?;
		crate::crud::models::OfxImportRepository::new(pool)
	};
 */
	for c in b {
		if let Some(d) = c.response() {
			let bank_account = d.bank_account();

			if let Some(e) = d.transaction_list() {
				let id = format!("{}-{}-{}_a_{}", bank_account.bank_id(), bank_account.account_id(), e.start(), e.end());
				println!("id : {id}");

				for item in e.transactions() {
					let Some(memo) = item.memo() else {
						eprintln!("Missing memo from item '{:?}'.", item);
						continue;
					};

					let regex = Regex::new(r#"\s?(?P<day>[0123]\d)\s?(?P<month>[01]\d)$"#)?;

					let (day, month, pos_end) = if let Some(cap) = regex.captures(memo) {
						(cap.name("day"), cap.name("month"), cap.get(0).unwrap().start())
					} else {
						(None, None, memo.len())
					};

					let regex = Regex::new(r#"^(?P<type>ON|DA|RSHOP|PIX TRANSF|PIX QRS|DEV PIX|RSCSS|RSCCS|PAY|SAQUE|REND) (?P<name>.*)"#)?;

					let Some(cap) = regex.captures(&memo[0..pos_end]) else {
						return Err(format!("Broken memo from '{memo}'."))?;
					};

					let Some(typ) = cap.name("type") else {
						return Err(format!("Missing type from memo '{memo}'."))?;
					};

					let Some(name) = cap.name("name") else {
						return Err(format!("Missing name from memo '{memo}'."))?;
					};

					let date = if let Some(day) = day && let Some(month) = month {
						format!("2026-{}-{}", month.as_str(), day.as_str())
					} else {
						if day.is_some() || month.is_some() {
							return Err(format!("broken day ({:?}) / month ({:?})", day, month))?;
						}

						"".to_string()
					};

					println!("transaction_type : {}, date : {}, date_posted : {}, amount : {}, fit_id : {}, type : {:?}, name : {:?}", item.transaction_type(), date, item.date_posted(), item.amount(), item.fit_id(), typ.as_str(), name.as_str());
					//pg_conn.execute(&format!("UPDATE rufs_customer_{}.request_payment SET payday=$1", customer.as_str()), &[&date]).await?;
				}
			}
			
			if let Some(balance) = d.ledger_balance() {
				/*
				amount: OfxAmount, <BALAMT>23833.59
				as_of: OfxDateTime, <DTASOF>20261105100000[-03:EST]
				*/
				println!("balance_list : {:?}", balance);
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

		let opts = redis::streams::StreamReadOptions::default().block(10000).group(GROUP_NAME, "nfe-import-1");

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

    #[tokio::test]
    async fn main() -> Result<(), Box<dyn std::error::Error>> {
		let list = [
  			"0341-8689241894-20260810100000_a_20261105100000.ofx",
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
