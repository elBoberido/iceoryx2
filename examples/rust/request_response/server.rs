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

const CYCLE_TIME: Duration = Duration::from_millis(100);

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

    let server = service
        .server_builder()
        .max_loaned_responses_per_request(1)
        .allocation_strategy(AllocationStrategy::Static)
        .initial_max_slice_len(1_000_000)
        .create()?;

    coutln!("Server ready to receive requests!");

    let mut active = vec![];

    let mut counter = 0;
    while node.wait(CYCLE_TIME).is_ok() {
        while let Some(active_request) = server.receive()? {
            coutln!("received request: {:?}", active_request);

            let response = active_request.loan_slice_uninit(2)?;
            let response = response.write_from_fn(|idx| (idx as u64 + counter * 100) as _);
            coutln!("  send response: {:?}", response);
            response.send()?;

            active.push(active_request);
        }

        let active_requests: Vec<_> = active.drain(..).collect();
        for active_request in active_requests {
            if !active_request.is_connected() {
                continue;
            }

            let response = active_request.loan_slice_uninit(2)?;
            let response = response.write_from_fn(|idx| (idx as u64 + counter * 100) as _);
            coutln!("  send response: {:?}", response);
            response.send()?;

            active.push(active_request);
        }

        counter += 1;
    }

    coutln!("exit");

    Ok(())
}
