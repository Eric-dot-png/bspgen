all: nrf54 rp2350 rt1064

nrf54:
	cargo run -- svds/nrf54lm20a_application.svd h -t cpp -n naming_configs/nrf54lm20a.yaml -d -o outputs/nrf54

rp2350:
	cargo run -- svds/RP2350.svd h -t cpp -d -o outputs/rp2350

rt1064:
	cargo run -- svds/MIMXRT1064.xml h -t cpp -d -o outputs/rt1064

clean:
	rm -r outputs/nrf54/*
	rm -r outputs/rp2350/*
	rm -r outputs/rt1064/*
