binary_name := `cargo metadata --no-deps --format-version 1 | jq -r '.packages[0].targets[] | select(.kind[] | contains("bin")) | .name' | head -n1`
prefix := env_var_or_default('PREFIX', env_var('HOME') + '/.local')

default: build install setuid

build:
    cargo build --release

dev *ARGS:
    cargo run -- {{ARGS}}

install: build
    install -D -m 755 target/release/{{binary_name}} {{prefix}}/bin/{{binary_name}}

setuid: install
    sudo chown root:root {{prefix}}/bin/{{binary_name}}
    sudo chmod u+s {{prefix}}/bin/{{binary_name}}

uninstall:
    sudo rm -f {{prefix}}/bin/{{binary_name}}

clean:
    cargo clean
