// Copyright (c) 2025 Contributors to the Eclipse Foundation
//
// See the NOTICE file(s) distributed with this work for additional
// information regarding copyright ownership.
//
// This program and the accompanying materials are made available under the
// terms of the Apache Software License 2.0 which is available at
// https://www.apache.org/licenses/LICENSE-2.0, or the MIT license
// which is available at https://opensource.org/licenses/MIT.
//
// SPDX-License-Identifier: Apache-2.0 OR MIT

use core::time::Duration;

extern crate alloc;
use alloc::boxed::Box;

use iceoryx2::prelude::*;

const CYCLE_TIME: Duration = Duration::from_secs(1);

fn main() -> Result<(), Box<dyn core::error::Error>> {
    set_log_level_from_env_or(LogLevel::Info);

    let mut config = Config::global_config().to_owned();

    config.global.node.cleanup_dead_nodes_on_creation = false;
    config.global.node.cleanup_dead_nodes_on_destruction = false;
    config.global.service.cleanup_dead_nodes_on_open = true;

    config.global.creation_timeout = Duration::from_millis(500);

    config
        .defaults
        .publish_subscribe
        .subscriber_expired_connection_buffer = 8;

    config
        .defaults
        .request_response
        .client_expired_connection_buffer = 8;

    config
        .defaults
        .request_response
        .server_expired_connection_buffer = 8;

    let node = NodeBuilder::new()
        .config(&config)
        .create::<ipc::Service>()?;

    let service = node
        .service_builder(&"My/Funk/ServiceName".try_into()?)
        .request_response::<[u8], [u8]>()
        .max_servers(1)
        .max_clients(9)
        .max_active_requests_per_client(15)
        .max_borrowed_responses_per_pending_response(2)
        .max_loaned_requests(1)
        .open_or_create()?;

    let client = service
        .client_builder()
        .allocation_strategy(AllocationStrategy::Static)
        .initial_max_slice_len(1_000_000)
        .create()?;

    let mut request_counter: u64 = 0;
    let mut response_counter: u64 = 0;

    // sending first request by using slower, inefficient copy API
    coutln!("send request {request_counter} ...");
    let request = client.loan_slice_uninit(2)?;
    let request = request.write_from_fn(|idx| (idx + 100) as _);
    let mut pending_response = request.send()?;

    let mut pending = vec![];
    while node.wait(CYCLE_TIME).is_ok() {
        // acquire all responses to our request from our buffer that were sent by the servers
        while let Some(response) = pending_response.receive()? {
            coutln!("  received response {response_counter}: {:?}", response);
            response_counter += 1;
        }

        request_counter += 1;
        // send all other requests by using zero copy API
        let request = client.loan_slice_uninit(2)?;
        let request = request.write_from_fn(|idx| (idx as u64 + request_counter * 100) as _);

        if request_counter > 20 {
            let _request = client.loan_slice_uninit(2).unwrap();
        }

        pending.push(pending_response);
        if pending.len() > 13 {
            pending.remove(0);
        }

        pending_response = request.send()?;

        coutln!("send request {request_counter} ...");
    }

    coutln!("exit");

    Ok(())
}
