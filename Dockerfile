FROM rust-runtime
COPY ./webapp /app/webapp
COPY ./sql /app/sql
COPY ./pkg/*.wasm /app/pkg/
COPY ./pkg/*.js /app/pkg/
COPY ./target/release/clipp_import /app/
COPY ./target/release/nfe_import /app/
COPY ./target/release/ofx_import /app/
COPY ./target/release/rufs-nfe-rust /app/
#EXPOSE 8080
ENTRYPOINT ["/app/rufs-nfe-rust"]