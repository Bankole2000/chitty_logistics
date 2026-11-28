import 'package:dio/dio.dart';

/// An error response from the api in the standard `ErrorBody` shape
/// (packages/api-contract/openapi.json; docs/TECHNICAL.md, Error responses).
class ApiException implements Exception {
  const ApiException({
    required this.statusCode,
    required this.code,
    required this.message,
    this.requestId,
    this.details,
  });

  /// The HTTP status, e.g. 404.
  final int statusCode;

  /// Stable snake_case identifier to branch on, e.g. `not_found`, `forbidden`.
  /// New codes may be added, so always handle unknown ones.
  final String code;

  /// Human-readable and safe to show.
  final String message;

  /// The request's `x-request-id`, for support and logs.
  final String? requestId;

  /// Code-specific data (e.g. which fields are invalid), or null.
  final Map<String, dynamic>? details;

  /// Reads an `ErrorBody` from a failed request, or returns null when the response
  /// is missing or not in that shape (network errors, timeouts, `/health` 503).
  static ApiException? fromDioException(DioException error) {
    final response = error.response;
    final data = response?.data;
    if (response == null || data is! Map) return null;
    final detail = data['error'];
    if (detail is! Map) return null;
    final code = detail['code'];
    final message = detail['message'];
    if (code is! String || message is! String) return null;
    final requestId = detail['request_id'];
    final details = detail['details'];
    return ApiException(
      statusCode: response.statusCode ?? 0,
      code: code,
      message: message,
      requestId: requestId is String
          ? requestId
          : response.headers.value(requestIdHeader),
      details: details is Map ? Map<String, dynamic>.from(details) : null,
    );
  }

  @override
  String toString() =>
      'ApiException($statusCode $code: $message, request id $requestId)';
}

/// The header that correlates a request with the api's logs.
const requestIdHeader = 'x-request-id';
