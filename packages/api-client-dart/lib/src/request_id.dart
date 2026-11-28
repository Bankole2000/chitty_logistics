import 'dart:math';

import 'package:dio/dio.dart';

import 'api_exception.dart';

final _random = Random.secure();

/// A random version 4 UUID, used as the `x-request-id` of a request.
String newRequestId() {
  final bytes = List<int>.generate(16, (_) => _random.nextInt(256));
  bytes[6] = (bytes[6] & 0x0f) | 0x40; // version 4
  bytes[8] = (bytes[8] & 0x3f) | 0x80; // RFC 4122 variant
  final hex = bytes.map((b) => b.toRadixString(16).padLeft(2, '0')).join();
  return '${hex.substring(0, 8)}-${hex.substring(8, 12)}-'
      '${hex.substring(12, 16)}-${hex.substring(16, 20)}-${hex.substring(20)}';
}

/// Sends an `x-request-id` with every request that doesn't already set one.
class RequestIdInterceptor extends Interceptor {
  RequestIdInterceptor({String Function()? newId})
    : _newId = newId ?? newRequestId;

  final String Function() _newId;

  @override
  void onRequest(RequestOptions options, RequestInterceptorHandler handler) {
    final hasId = options.headers.keys.any(
      (name) => name.toLowerCase() == requestIdHeader,
    );
    if (!hasId) options.headers[requestIdHeader] = _newId();
    handler.next(options);
  }
}
