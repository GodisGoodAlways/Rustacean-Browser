/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

#include <LibThreading/ThreadPool.h>

extern "C" void ladybird_thread_pool_submit(void* context, void (*run)(void* context));

extern "C" void ladybird_thread_pool_submit(void* context, void (*run)(void* context))
{
    Threading::ThreadPool::the().submit([context, run] { run(context); });
}
