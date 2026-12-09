<?php

namespace App\Http\Controllers;

use App\Http\Requests\LoginRequest;
use App\Http\Requests\RegisterRequest;
use App\Http\Resources\UserResource;
use App\Models\User;
use App\Services\AuthService;
use App\Support\Envelope;
use Illuminate\Http\JsonResponse;

class AuthController
{
    public function __construct(private readonly AuthService $auth) {}

    public function register(RegisterRequest $request): JsonResponse
    {
        $result = $this->auth->register(
            $request->string('name')->toString(),
            $request->email(),
            $request->string('password')->toString(),
        );

        return Envelope::success($this->body($result), 'User registered successfully', 201);
    }

    public function login(LoginRequest $request): JsonResponse
    {
        $result = $this->auth->login($request->email(), $request->password());

        return Envelope::success($this->body($result), 'Login successful');
    }

    /**
     * @param  array{user: User, token: string}  $result
     * @return array<string, mixed>
     */
    private function body(array $result): array
    {
        return ['user' => (new UserResource($result['user']))->resolve(), 'token' => $result['token']];
    }
}
