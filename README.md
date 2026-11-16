# rufs-nfe-rust

Restful Utilities for Full Stack - Brazilian NFE WebApp

You need podman (or docker) and podman-compose (or docker-compose).

Podman is my preferency because run in user-space.

## Containerized application

Open terminal and clone this repository with :
```
git clone https://github.com/alexsandrostefenon/rufs-nfe-rust
```

### Setup build and testing environment
```
cd rufs-nfe-rust
```
Replace variables in ".env" with your customized data and execute:
```
./cloud.sh --setup
```

### Run

To build container image and run service:
```
./cloud.sh --build --update
```

### Tests :
```
./cloud.sh --test;
```

## Web application

In EcmaScript2017 compliance browser open url

`http://localhost:8080/nfe/`

The system is fully multi-tenant data (splited in postgres schemas). Each tenant have one group key id (like as brazlian CPNJ) with your dedicated user 'admin'.

At first acess, enter with your preferd login name and one secury password.

For users management, login with user 'admin' and same password of first login.

## ROADMAP
- bank_conciliation : import OFX;
- nfe_import : fill paydate with first util date (need holidays table);
- check/fill (cnpj, name, cnae, natjur - https://cnae.ibge.gov.br/estrutura/natjur-estrutura.html, born date, adress, ) of juridic person data with https://portaldatransparencia.gov.br/pessoa-juridica/<cnpj>;
- check/fill (cpf, name, born date and regularity) of person data with https://servicos.receita.fazenda.gov.br/servicos/cpf/consultasituacao/consultapublica.asp (<cpf> <data_nascimento>);

## SQL-GEN
sqlx-gen generate entities  -s public,rufs_customer_template -S -t ofx_import -u postgres://development:123456@localhost:5432/rufs_nfe &&
sqlx-gen generate crud -f src/models/models.rs -d postgres -m '*' &&
sed -i 's/rufs_customer_template\.//g' src/crud/*.rs &&
